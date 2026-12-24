# 任务: retire-schema-json-for-native-protocol

> 依据 `design.md`（对齐说明 / D-1…D-14 / C1–C14 / Q-1…Q-8）与 `proposal.md` 的验收标准（AC-1…AC-11）。**次序即依赖**：模型登记与协议地址派生（C1 / C2，含 DTO 字段换形）→ 退役面删除与协议命名闸（C5 删除面）→ 双集合抽取与 scan（C3）→ 协议格式化管线（C4）→ 契约装配与协议投影（C5 / C7 的 `api/mod.rs` / `dto.rs` 面）→ 判据面 12 值（C6）→ 写盘与门禁（C8 + D-1 文案）→ 已接线 2 份协议最小修复（C14）→ Shell 命令面（C9）→ Agent 工具面与知识（C10）→ 提示词语料（C11）→ 绑定重生成与守卫（C13，**前置于前端**）→ 前端架构视图（C12）→ 版本与收口 → 交接测试相位。
> **本相位零契约资产落盘**：不写 `.schema.json` / `.md` / `.i.*`（`design.md` 对齐说明）；`archi_contract(action = "generate")` 随工具退役，本 change 不再调用。**接口面处置**：11 个涉及模块中 10 组记「接口面留白 / 无可用契约」、`Desktop.GeneratedBindings` 记 `api = none`（显式无接口面）（`design.md` `### 契约资产与接口面处置（接口面留白 / 无可用契约）`）——盘上存量 `.schema.json` 是旧 schema 载体（本变更整件退役、停读停写），本相位零契约资产落盘，接口载体换原生协议文件（属实现相位源码面）。**拓扑零改动**：不调 `archi_element`；`archi_relation` 仅一次登记定稿（下条）。**数据面零改动**（D26，经 **D-10** 修订）：不删 35 份 `.schema.json`、不补 `api = "none"`、不重写其余 22 份 `.i.rs`（+ `Backend.Shell` 的 `src/lib.i.rs` 两行 op 名对齐，D-10 ②）、不首次刷头注释块、不新增 `#[path]` 接线；**裁决例外恰三条**：D-9 的 `config.json` `ignore` 过渡期豁免（`Backend.Core.Archi` / `apiMissing`）、**D-10 ①** 的模型登记定稿（`AgentRuntime→Core.Archi` 的 `apis` 删 `ApiStatus`，**已落盘**）、**D-10 ②** 的 `src/lib.i.rs` 两行对齐。**回溯重做裁定（D-10 … D-14）的落地任务见阶段 16**；阶段 14 的「模型逐字不动」与「23 份 `.i.rs` 零改动」两处措辞以 D-10 的口径为准。
> 测试用例的编写由测试相位承接；本清单只含生产改动与**既有断言 / 夹具**的随动（写在所属源码任务内，不单设测试任务、不写 `cargo test` / `pnpm test`）。

## 0 · 前置核对（零落笔）

- [x] `archi_detail` 读齐 11 个涉及模块与 4 个禁止修改模块的 `entry` / `path` 覆盖读数（`design.md` 对齐说明的 15 行表逐项对拍）；记录 `archi_check` 起点读数：`status = warnings` / `passed = true` / `errors` / `apiErrors` / `structuralErrors` 空 / `artifacts` 三列全空；存量 `apiEntryMissing 30` / `apiUndeclared 3` / `docMissing 23` / `schemaMissing 21` / `apiWithoutPath 6` / `undeclaredDependency 28` / `suppressed` 条数
- [x] 记录版本基线：`packages/desktop/package.json` `version` 现值；`tauri.conf.json` 仍 `"version": "../package.json"`；`src-tauri/Cargo.toml` 的 crate 版本行（不随动）
- [x] 确认数据面现状（本 change 不动）：`find . -name '*.schema.json' | wc -l` = 35；25 份 `.i.rs` 在盘；仅 2 份接线（`crates/core/archi/src/lib.rs` / `crates/infra/archi/src/lib.rs` 的 `#[path = "lib.i.rs"]`）；`.dev-team/architecture/graph/model/*.toml` 六文件与 `.dev-team/architecture/models/**` 契约资产（35 份 `.schema.json` + 在盘 `.md`）`git hash-object` 清单记录（收口比对零 diff；逐模块接口面处置 = 接口面留白 / 无可用契约）
- [x] 记录 `git status --porcelain` 起点（只有本 change 目录的 `design.md` / `tasks.md` + 既有 `proposal.md` / `explore.md` / `specs/**` / `reports/**`）

## 1 · 模型登记与协议地址派生（C1 / C2 · `parse/toml.rs` / `model.rs` / `graph.rs` / `dto.rs` / `edit/**` / `api/paths.rs`）

- [x] `parse/toml.rs`：`RawElement.api: Option<String>`（`#[serde(default)]`）；三态形态校验同 `entry`（`"none"` ∨ repo 相对源文件路径，四扩展名 `rs/ts/tsx/js/jsx`；空串 / 无扩展名 / `..` 段 / 盘符 / 数组 / `"declared"` ⇒ `invalidValue` 并列三态）；`ELEMENT_FIELD_NAMES` 七项同序不变
- [x] `model.rs`：`Element.api: Option<String>`；`dto.rs` 删 `ApiStatus` 枚举 / `as_str` / `ALL`（第四面词表退场；`api/check.rs` / `drift/mod.rs` / `api/mod.rs` 的读法随各自阶段换 `Option<String>` 三态）
- [x] `graph.rs`：`entry_outside_path()` → `outside_path()`（一次遍历判 `path` / `entry` / `api` 三字段，每处越界一条 `DiagnosticKind::OutsidePath`，`message` 必点名字段）；`duplicatePath` 增第三对象「重复的协议地址」（显式 `api` 与 `entry` 派生撞车同判，`message` 分指根 / 入口 / 协议地址并点名双方 FQN）；`within_path` / `range_covers` 复用
- [x] `dto.rs`：`DiagnosticKind::EntryOutsidePath` → `OutsidePath`（`as_str` → `"outsidePath"`；`ALL` 仍 11 值同序换名）；`ArchiElement.api: Option<String>` 与 `ArchiElementBrief.api` 同形；`ArchiElement.doc` 投影口径换口（`api` 非 `none` 时零判据读者、原样投影）；`ArchiApiRef { contract_path, api_path }`（两字段，在盘才给串；`status` / `schema_path` / `generated_path` 三字段离场）；`ArchiApiCheck { meta, unformatted, orphaned }`（`mismatched` / `missing` 离场——阶段 4 `artifact_check` 与阶段 9 / 10 出参换形的前置）
- [x] `edit/mod.rs` + `edit/warnings.rs`：六条 warnings 换锚（第 3 条 `docMissing` 尾句换协议 / `format`；第 4 条 `apiUnexpected` 判「`api = "none"` 而协议 i 文件在盘」；第 5 条删除后 i 文件仍在盘；第 6 条 `duplicatePath` 增协议地址；`kind` 字面量取各自 `as_str`；路径派生走 `api::paths::api_rel` / `contract_path`；`upsert_warnings` 仍收 `&Model`；降噪不变式：只改 `summary` / `metadata` / `doc` ⇒ warnings 恒空）
- [x] `api/paths.rs`：`schema_path` / `schema_rel` → `api_path(root: &Path, element: &ArchiElement) -> Option<PathBuf>` / `api_rel(element: &ArchiElement) -> Option<String>`（派生读 `api` 三态 + `entry` + `kind`）；`schema_fqn` 删除（归属走地址索引，D-5）；`generated_rel(entry, kind)` 升格为协议默认地址派生（公式 `<入口目录>/<入口主干>.i.<ext>` 不变）；`generated_path` 删除（并入 `api_path`）；`api` 显式路径归一（剥 `./`、POSIX、形态判定同 `entry`）；`ts_import_specifier` / `entry_state` / `generation_entry` / `within_path` / `normalize_root` / `checked_root` 逐字不动
- [x] `api/mod.rs`（仅 `api_ref` 投影面）：`ref_projection` / `api_ref` / `api_ref_of` 换两字段（`contractPath` / `apiPath`，在盘才给串；`status` 随 `ApiStatus` 退场、`generatedPath` 分支随 `generated_path` 删除清零）——不碰 `load_contracts` / `interface_asset` / `reexport_aliases_of` / `meta()` / `bootstrap`（`bootstrap` 归阶段 2 随退役删除，其余归阶段 5 契约装配）
- [x] 同批随动（既有断言）：`parse/toml_test.rs`（`api` 三态 / 旧二值被拒 / 值面四类拒收）、`model_test.rs`、`graph_test.rs`（三字段越界 / 三对象重复 / `outsidePath` 线词）、`dto_test.rs`（`DiagnosticKind` 线词 11 值 / `ArchiElement.api` 三态 / `ArchiApiRef` 两字段 / `ArchiApiCheck` 三键）、`edit/*_test.rs`（warnings 条件与尾句）、`api/paths_test.rs`（`api_path` / `api_rel` / 显式 `api` 归一 / `#[path]` basename 等值断言照旧）

## 2 · 退役面删除与协议命名闸（C5 的删除面 · `api/{schema.rs,contract.rs,emit/**,render.rs,diff.rs}` + `api/naming.rs`）

- [x] 退役整件删除：`api/schema.rs` + `schema_test.rs`、`api/contract.rs` + `contract_test.rs`、`api/emit/**`（`mod.rs` / `rust.rs` / `ts.rs` + 三份 `*_test.rs`）、`api/render.rs` + `render_test.rs`、`api/diff.rs` + `diff_test.rs`（D-4）——`api/mod.rs` 同批摘除对应 `pub mod` 声明 / `use`，删 `bootstrap` / `BootstrapDrafts` / `render_all` / `artifact_check` 及只被退役面消费的辅助单点（按实测零引用清理；`artifact_check` 两列职责归阶段 4 `format.rs`）——MUST NOT 以换名方式保留任何 schema 闸或渲染器
- [x] `api/naming.rs`：删 `function_alias` / `pascal_case` / `companion_map` / `verify_companions`；新增 `pub fn verify_protocol(language: Language, source: &str) -> Result<(), ApiError>`（语法 + 命名：trait 名 `Ops` / 有 `fn` 声明必有 `pub trait Ops` / Rust 类型 PascalCase 与方法 snake_case / TS 成员 `public` 且 constructor 不写 `public` / 文件内不得重名；语法错 `ApiError::Syntax`、命名错 `ApiError::Contract`；parser 与 `api/extract/{rust,ts}.rs` 同一份）
- [x] 语料随动（生成面退役）：`tests/corpus/emit/**` 整目录删除；`tests/golden_test.rs` 的 emit golden 段（`emit_corpus_root` / `emit_case_dirs` / `run_emit_case` / `EmitCase` 与快照对拍）整段删除；`api/paths_test.rs` 中引用 `emit::ts::render` / `EmitTarget` 的渲染对照用例同批删除；`tests/corpus/dsl/**` 与 `tests/golden_test.rs` 的 DSL 段实测确认（现语料零 `api` 字段，预期零改动，诊断线词命中则随 `outsidePath` 换名）
- [x] 同批随动（既有断言）：`api/mod_test.rs` 中 `bootstrap` / `artifact_check` / `render_all` / `emit` / `schema` 相关用例随退役删除（其余断言在阶段 5 按新形状重录）

## 3 · 双集合抽取与 scan（C3 · `api/extract/**` + `scan/**`）

- [x] `scan/mod.rs`：删 `if is_generated_file_name(&rel) { continue; }`（读 `.i.*`，其 `use` / `import` 成为依赖事实）；`is_generated_file_name` 保留为命名判据单点（orphan / 收录集识别 / 写闸射程），不再当跳过开关
- [x] `scan/rust.rs`（+ `scan/ts.rs` 若涉及）：Rust resolver 能解 `crate::<链>::api_gen::X`（`#[path] mod api_gen` → 同目录 `<主干>.i.rs`，与 `extract/rust.rs` 的 `#[path]` 定位同一「模块树 → 文件」映射；读盘面限根三纪律：反斜杠归一 / 分段折叠 / `join` 后复核在观察根下；不命中不 panic、不新增错误变体）
- [x] `scan/owner.rs`：`OwnerIndex` 换协议地址索引（地址 → 元素直查，双射）；删 strip-candidates 三候选并集与 `Owner::Ambiguous`
- [x] `api/extract/mod.rs`：实现导出集排除协议文件（`.i.*` / `#[path] mod api_gen` 指向的文件）；协议声明集（只读 `.i.*`）；两集合同构 `ApiSymbol`（零第二套比较器）——抽取面纪律不变；**已接线元素（`wired` 事实为真）的协议类型声明（非 `Function`）由阶段 5 的装配面并入实现导出集**（D-8；否则两元素 153 + 2 份协议类型全量 `apiUnfulfilled`，与 AC-5「读数稳定」相悖）
- [x] `api/extract/rust.rs`：协议声明集读 `pub trait Ops` 方法（`-> impl Future<…>` 判 async）/ `pub struct/enum/type` / `pub use …::X;` / `impl Ops for ()` 或 `impl <C>Protocol for <C>` 见证（不进导出集，供 S2）；实现导出集排除协议文件
- [x] `api/extract/ts.rs`：协议声明集反向只认 `export declare function/const/class`（有体实现函数 MUST NOT 进声明集）、`export interface/type`、`export type { X } from './y.i'`、`satisfies typeof apiGen.x` / `export const X: typeof apiGen.X = class {…}` 见证（S2 / S3）、`import type * as apiGen from './x.i'` 链接（S1）；实现导出集排除 `.i.ts`
- [x] 同批随动（既有断言）：`api/extract/{mod,rust,ts}_test.rs` 双集合夹具（协议在盘 / 缺席两态；旧 schema 语料清理不双读）、`scan/*_test.rs`（读 `.i.*` 的条目级账目 / 归属索引 / resolver 同源）

## 4 · 协议格式化管线（C4 · **新增** `crates/core/archi/src/api/format.rs`）

- [x] 新增 `api/format.rs`：`pub struct ProtocolAddress { fqn, path, rel }`（`rel` 经 `display` 同源）；`pub fn protocol_addresses(root: &Path) -> Result<Vec<ProtocolAddress>, ApiError>`（跳过 `path` 空 / `api = "none"` / 派生不出；显式 `api` 或 `entry` 派生；去重排序）——**收录集单点**（两闸与 `archi_api_format` 共用，零第二份遍历）
- [x] `pub fn format_source(source: &str) -> Result<String, ApiError>`：顺序过 `RULES`（`const RULES: &[fn(String) -> Result<String, ApiError>] = &[header_block];` 现在只 R0）；R0 头注释块（标记围栏 `// >>> archi-protocol-header … // <<<`；有标记整段替换（含两行标记）/ 无标记文件最前 prepend 一块 + 空行 / start 多处或缺 end 或 end 在 start 前 ⇒ `ApiError::Contract` 点名文件与成因）；R1 归组 / R2 定义序 / R3 见证序 / R4 只在未来位（MUST NOT 实现）
- [x] 两段头注释文本常量（Rust / TS；`{fqn}` / `{entry}` / `{stem}` 槽位；实现侧须知唯一来源——接线 / 见证写法 / lint 陷阱 / 跨元素纪律；`MUST NOT` 在 `archi-knowledge.md` 抄第二份）
- [x] `pub fn plans(root: &Path) -> Result<Vec<GeneratedFile>, ApiError>`：收录集 × `format_source` → 应写集（只含在盘；缺盘不造；`api = "none"` / 派生不出零出现；模型结构错 / 地址非法 ⇒ `Err` 零写盘）
- [x] `pub fn artifact_check(root: &Path) -> Result<ArchiApiCheck, ApiError>`：`unformatted = format_source(原文) != 原文`；`orphaned` = 盘上命名符合 `.i.*` 判据且不在收录集（`walk_source_files` + `is_generated_file_name` + `display` 单点；不删只报）；缺协议文件不进任何列
- [x] 纯读盘纪律自证：`api/format.rs` 零 `fs::write` / 零 `create_dir_all` / 零 `std::process`

## 5 · 契约装配与协议投影（C5 / C7 · `api/mod.rs` 的 `load_contracts` / `meta` / 投影面 + `dto.rs` 的 `interface_asset` / `ArchiInterfaceAsset`）

> 前置：阶段 3（协议声明集双集合）与阶段 4（`format.rs` 的 `plans` / 头注释常量）已落；本阶段的 `load_contracts` / `interface_asset` / `meta()` 摘要三项不得前移至阶段 3 / 4 之前。

- [x] `api/mod.rs`：`load_contracts` 换读协议声明集（`ApiSnapshot` 字段随换：不再读 `<叶段>.schema.json`；`api` 读法换 `Option<String>` 三态）；**已接线元素协议类型声明并入实现导出集（D-8）**：`wired` 为真（S1 接线事实：Rust 入口 `#[path = "….i.rs"] mod api_gen;` / TS 入口 `import type * as apiGen`）时把协议声明集里的非 `Function` 符号（`pub struct/enum/type` / `export interface/type` / `export declare class`）并入该元素 `symbols`，`pub trait Ops` 方法 / 见证 / 常量 MUST NOT 并入，未接线元素不并入；`ApiCheckInput` 字段随换（协议声明集 + 依赖事实 + 收录集射程；`check::check` 入参，阶段 6 消费）；`meta()` 摘要源按 **D-3** 改取 `format.rs` 头注释常量 + 规则标识（`api/common.json` 与 `parse_common` / `CommonRule` / `COMMON_JSON` 同批退役；`ApiMeta.common` / `schema_uri` 随 schema 面清理）；`reexport_aliases_of` 换源（祖先元素的协议 reexport 别名：Rust `pub use …::X as <alias>;` / TS `export type { X as <alias> } from './y.i'`；一跳别名才成条目；无则空数组；字段不省略）；`display` 不动
- [x] `dto.rs`（`interface_asset` 投影）与 `ArchiInterfaceAsset`：四数组来源换协议声明集（`ops` / `classes` / `types` / `reexports`）；`path` = 协议地址（在盘才给串）、`bytes` = 协议文件字节；`categories` 删除；`abstract` 措辞换协议版（「协议未写（i 文件不在盘）」「协议留白」「协议不可解析」三句结构不变）；`reexported_as` 换源；`ArchiReexportAlias` 形状不变
- [x] 同批随动（既有断言）：`api/mod_test.rs`（`load_contracts` / `meta` 摘要 / `interface_asset` / `api_ref` 等用例按新形状重录；`$defs` 断言随 `lib.i.rs` 重写（阶段 8）重录）、`dto_test.rs`（`ArchiInterfaceAsset` 无 `categories` / `abstract` 措辞 / `reexportedAs` 换源）
- [x] `crates/core/archi/src/resolve.rs`（+ `resolve_test.rs` 既有断言随动）：三资产面换协议面——`ResolveGaps.schemas` / `.generated` 两数组 → `.protocols` 单数组（五数组 `unowned` / `paths` / `entries` / `docs` / `protocols`）；`ResolveAssets.schema` / `.generated` 两桶 → `.protocol` 单桶、`ResolveAssetFiles.schema` / `.generated` → `.protocol`；`element_facts` 的 `schema` / `generated` 两条缺口并为 `protocol` 一条（`paths::api_rel(element).is_some() && !assets.protocol.present` = 「有协议地址而协议不在盘」）；`asset_facts` / `push_asset_files` 随换（协议地址 `api_rel` + 在盘事实，`generated_path` 分支随退役清零）
- [x] `crates/core/archi/src/search.rs`（+ `search_test.rs` 既有断言随动）：doc 检索第二条固定规则由在盘 `<叶段>.schema.json` 换在盘协议文件（`api::paths::api_rel(&dto::to_element(element)).map(|rel| root.join(rel))`，与在盘 `<叶段>.md` 并列）；`SearchOutcome.doc` doc 同换；检索语料 = 在盘 `.md` ∪ 在盘协议 `.i.*`
- [x] `crates/core/archi/src/relation.rs`：`facts_at` 删契约投影分支（`api::load_contracts` 查表与 `<C>Protocol` 伴生名映射随 `Contract` 面退役）；`drift::edge_used_for(&edges)` 直判（名字逐字比对，零重写）；`edge_facts` / `PairFacts` 形状不变

## 6 · 判据面 12 值（C6 · `api/check.rs` + `drift/{report.rs,config.rs,mod.rs}` + `tests/corpus/drift/**` + `tests/vocabulary_test.rs`）

- [x] `drift/report.rs`：`ArchiApiFindingKind` 12 值（删 `apiRefMissing` / `apiConstructorDeclared`；`apiMissing` → `apiUnfulfilled`、`schemaMissing` → 新 `apiMissing`；增 `protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked`）；`ALL: [Self; 12]` + `as_str` 同序；`FixScope` 九值（`Schema` → `Api`，线词 `api`）；`api_fix_scope` 12 行（`protocolForeignDep` → `Api`、`protocolUndeclaredDep` → `RelationApis`、`protocolUnlinked` → `Api`）；`severity(kind, element_has_code)` 成员随动（P1 六项含两闸恒 error；`apiUnfulfilled` P3；`protocolUnlinked` / `docMissing` / 新 `apiMissing` warn）；`ArchiDriftKind` 十值不动
- [x] `drift/config.rs`：`checks` 封闭集 21 → 22 值（删 2 增 3 + 两条改名）；arity 表随实测（`Err` 文案并列 22 合法值与本形态可用清单；旧 `apiConstructorDeclared` / `apiRefMissing` ⇒ 显式 `Err`）
- [x] `api/check.rs`（`ApiCheckInput` 字段换面见阶段 5）：`category_of` 八组（`entry` / `contract` / `relation` / `reexport` / `nesting` / `protocol` / `doc` / `api`；`constructor` 删、`schema` 改名）；求值链照 spec（`api = "none"` 支 `apiUnexpected` → `docMissing` → `apiEntryMissing`；并列段 ⓐ `apiMissing` ⓑ `docMissing` ⓒ `apiEntryMissing`；实现段 ①②③ 单支首错；pair 锚点 ⓐ→ⓔ；`protocolUnlinked` 元素锚点、逐元素至多一条、同词分指 S1/S2/S3 并点名期望落点文件）；`apiRelationMismatch` 取值域换「目标元素协议公共面」（目标无协议地址跳过不报）；`apiUndeclared` 只读协议声明集、只报非 Function；`apiShadowing` 读协议类型名集；`apiUnexpected` 判 i 文件在盘；`remedies` 出路句换原生协议口径（Rust `pub fn` / `impl Ops for ()` 见证 / `#[path] mod api_gen` 接线；TS `export function` / `export const` / `satisfies typeof apiGen.x`；零 `<C>Protocol` / `$defs` / `x-function` / `as <别名>`）
- [x] `protocolForeignDep` / `protocolUndeclaredDep`：pair 面 error；射程 = 收录集（调 `format::protocol_addresses`，盘上非收录集 `*.i.*` 零 finding）；依赖事实来自 `scan` 读 `.i.*`，relation 名单 = `apis ∪ types`（手写 oracle，D11）
- [x] `drift/mod.rs`：`apiWithoutPath` 换锚（元素有协议地址 ∧ `path` 空；对所有 kind 一致；`occurrences` 恰一条 = `api_rel` 协议地址 + `line = 0`；`message` 换协议口径：点名 FQN / kind、协议面不在判据射程、协议文件在盘也从未被读取）；`CheckError::Syntax` 承接协议文件语法错（旧 `.schema.json` 不再输入）；`model_warnings` 的 occurrence 取 `paths::api_rel`；`api_findings` 装配单点不变；`edge_used_for` 去 `contract` 入参（签名 `pub(crate) fn edge_used_for(edges: &[&DependencyEdge]) -> UsedKinds`，名字逐字比对——与阶段 5 的 `relation.rs` 直判同批）
- [x] 语料随动：`tests/corpus/drift/**`（`.schema.json` 夹具换「协议 i 文件在盘 / 缺席」两态；旧 schema 语料清理，不得留双读）与 `tests/golden_test.rs` 的 drift 段（`DRIFT_CASES` / 快照 / `occurrences-aggregated` 的 `line = 0` 与 `apiWithoutPath` 换锚断言）按实现期实测重录（只经 `DESKTOP_GOLDEN_REWRITE=1` 重写）；`tests/vocabulary_test.rs` 词表断言换 12 / 22 / 11（`ArchiApiFindingKind` 12 值三面对拍、`checks` 22 值 = 10 + 12、`category` 八组用词；`DiagnosticKind::ALL` 11 值换名与 `ApiStatus` 第四面删除的残留清理）
- [x] 同批随动（既有断言）：`drift/report_test.rs`（12 值 / 12 行映射 / `FixScope` 改名 / 档位）、`drift/config_test.rs`（22 值 / arity / 未知值并列）、`drift/mod_test.rs`（换锚 / `Syntax` / 词表）、`api/check_test.rs`（词表 / 类别 / 顺序 / remedies / 两闸 / `protocolUnlinked`；`Contract` / `validate_schema` 夹具清零）、`drift/fact.rs` + `fact_test.rs`（若共享 `FixScope` / 契约面词表则随动，按实测）

## 7 · 写盘单点、门禁与 D-1 步语义（C8 · `infra/archi/**` + `orchestration/{port,steps}.rs` + `workflow/{state,phase_table}.rs`）

- [x] `crates/infra/archi/src/api_artifacts.rs`：`write_artifacts` 的应写集输入换 `archi::api::format::plans` 产物（先比对后写、`unchanged` 不重写、越根复核、非原子、只增只改从不删逐字沿用；`fs::write` / `create_dir_all` 仍仅此一点）
- [x] `crates/infra/archi/src/runner.rs`：`LocalArtifactGenerate::run` 改调 `archi::api::format::plans` + `write_artifacts`（D-1；`ArtifactGenerateOutcome { written, unchanged, diagnostics, fault }` 形状不变、取消置位语义不变）；`CheckError::Syntax` 范围换协议语法错；`FIX_HINT` 的 scope 名随 `FixScope::Api`；`passed` 派生 / 报告落盘 / `MAX_REPORT_CHARS` 逐字不变
- [x] `crates/core/orchestration/src/port.rs`（仅 doc）：`ToolCommand::ApiGenerate` / `ToolStepOutput::ApiGenerate` / `ArtifactGenerateOutcome` / `ArtifactGenerateRunner` 的「契约生成 / 渲染 / 生成物」措辞换「协议格式整理 / `archi::api::format::plans` / 头注释块」；变体 / 字段 / trait 签名逐字不变
- [x] `crates/core/orchestration/src/steps.rs`：`// 契约生成步` 注释与「契约生成 runner 未装配（组合根缺 `ArtifactGenerateRunner`）——拒绝静默成功」文案换「协议格式 runner」口径；`ToolCommand::ApiGenerate` 臂转发 `generate.run(&step.root, cancel)` 逐字不变
- [x] `crates/core/workflow/src/state.rs`：`StepNode::ApiGenerate` / `RunStepKind::ApiGenerate` 两处 doc 换口（变体名与 `as_str` 值 `api_generate` 不变）；`crates/core/workflow/src/write/phase_table.rs`：dev-design / code-analyze 两处 `ApiGenerate` 步注释换「协议格式整理」口径（步序列 / `on_fail` / `ARCHI_FEEDBACK_LIMIT` 逐字不变）
- [x] 同批随动（既有断言）：`api_artifacts_test.rs`（应写集来源换 `plans`）、`runner_test.rs`（`expected_written` 基准换 `format::plans`；语法错用例换协议文件）、`steps_test.rs`（未装配文案 needle：`ArtifactGenerateRunner` 保留、旧「契约生成 runner 未装配」换新文案）、`port_test.rs` 零改动（形状断言不变，实测确认）

## 8 · 已接线 2 份协议文件最小修复（C14 · D-2）

- [x] `crates/core/archi/src/lib.i.rs`：op 段按 A 形态重写——`pub trait Ops`（`-> impl Future<Output = T> + Send` 的 async 声明 + 同步方法）+ `impl Ops for ()`（`super::…` 转发）；类型段保留 `pub struct/enum/type`、删除退役符号（`ApiStatus` / `BootstrapDrafts` / `ArtifactDiff` / `Contract` 等）并对齐本变更后的 DTO 形状（`ArchiApiRef` 两字段 / `ArchiInterfaceAsset` 无 `categories` / `ArchiApiCheck` 三键 / `ArchiElement.api` 三态 / `OutsidePath` 线词）；模块头注释换「协议（手写真相）」口径；`#[path = "lib.i.rs"] mod api_gen;` 与 `pub use api_gen::*;` 接线逐字不动
- [x] `crates/infra/archi/src/lib.i.rs`：同式重写（`pub trait Ops` + `impl Ops for ()`；`LocalArchiCheck` / `LocalArtifactGenerate` 类型声明保留）；接线逐字不动
- [x] `crates/core/archi/src/lib.rs` / `crates/infra/archi/src/lib.rs`：`pub use` 出口面收敛（删退役名；如列到 `format` 公开面则补导出）；接线行不动
- [x] 编译自证：`cargo check -p archi` 与 `cargo check -p archi-runtime`（或对应包名）干净、`clippy` 零告警（D25「已接的以能通过编译为准」）；其余 23 份 `.i.rs` 逐字未改（`git diff --stat` 只含这 2 + 清单内文件）
- [x] 同批随动（既有断言）：`crates/core/archi/src/lib_test.rs`（出口面清单 / 零命中锚 / `$defs` 项数按重写重录）、`crates/infra/archi/src/lib_test.rs`

## 9 · Shell 命令面（C9 · `commands/archi/mod.rs` / `commands/mod.rs` / `bindings/mod_test.rs`）

- [x] `commands/archi/mod.rs`：新增 `pub fn archi_api_format(root: String) -> Result<ArchiApiWriteOutcome, String>` 与 `pub fn archi_api_format_inner(root: &Path) -> Result<ArchiApiWriteOutcome, String>`（`check_root` → `archi::api::format::plans` → `write_artifacts` → 错误映射）；删除 `archi_api_generate` / `archi_api_generate_inner`；`archi_api_check` / `archi_api_check_inner` 出参换 `ArchiApiCheck` 三键；模块头 doc 换面（七命令、唯一写命令 `archi_api_format`、零领域规则、零 `fs::write`）
- [x] `commands/mod.rs`：`all_commands!` 清单 `$crate::commands::archi::archi_api_generate,` → `$crate::commands::archi::archi_api_format,`（同位置换名，命令数 7 不变）
- [x] `commands/atomic.rs`：doc 注释 `archi_api_generate` → `archi_api_format`
- [x] `src-tauri/src/bindings/mod_test.rs`：清单守卫随动（`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 长度 7 不变、`archi_api_generate` 零命中、`archi_api_format` / `archiApiFormat` 在场；`DTO_TYPES` / `ARCHI_DTO_TYPES` 按实测删 `ApiStatus`；尾部追加序断言换 `archi_api_format`；退场键零命中断言）
- [x] 同批随动（既有断言）：`commands/archi/mod_test.rs`（三键出参 / `archi_api_format` 命中 / `archi_api_generate` 零命中 / `outsidePath` 线词 / 命令名清单）

## 10 · Agent 工具面与架构知识（C10 · `crates/infra/agent/src/**`）

- [x] `sdk/tools.rs`：`validate_interface` 换协议写闸——射程 = 文件名 `<主干>.i.rs` / `<主干>.i.ts`（`scan::is_generated_file_name`，**不读模型、不按 TOML 收录集判**）；判据 = 语法 + `api::naming::verify_protocol(<语言>, <候选文本>)`（单文件、零模型）；`edit` 校验替换后的完整候选正文；失败 `Err` 第一行自足（文件 + 期望 + 出路）+ 零落盘；成功响应行「协议已校验」（旧「接口已校验」零命中）；非协议路径零校验；不碰 `ProtectRules` / 沙箱 / 写权
- [x] `sdk/archi_tool.rs`：`archi_contract` 只剩 `format` 分支（`api::format::plans` → 逐份 `ProtectRules` → `ArchiContext.writer` 的 `write_artifacts` 单点；响应层拼 `{ written, unchanged, conflicts }`；`bootstrap` / `generate` 与 `element` 参数一律 `is_error` 点名合法值 / 参数不存在；缺盘不造 / 孤儿不动 / 冲突整批零写盘 / 端口缺席 `is_error`）；`archi_check` 读 `artifacts` 两槽；`api` 参数解析三态字符串
- [x] `sdk/mount.rs`：`archi_contract` 描述五句（用途 / 缺盘不造 / 孤儿常态 / 覆盖风险与 `git status` / 冲突处置）+ 参数去掉 `element`、`action` 封闭一值 `format`（`required = ["action"]`）；`archi_check` 的 `artifacts` 句换 `unformatted` / `orphaned`（描述面无 `mismatched` / `missing` / `scope` 三档措辞）；`archi_element.api` 描述换三态散文（省略 / `"none"` / 路径 + 形态约束；`declared` 零命中）
- [x] `sdk/archi_drift_view.rs`：`check_problems` 的 `artifacts` 两槽；`apiErrors` / `apiWarnings` 分槽随 12 值词表
- [x] `sdk/preclose.rs`：`artifact_check` 换 `format::artifact_check` 两槽；载荷随 `check_problems`；`CheckError::Syntax` 文案口径
- [x] `sdk/atomic.rs`：doc 注释 `archi_api_generate` → `archi_api_format`
- [x] `archi-knowledge.md`：删 schema / `x-` 五项 / reexport 语法教学；**新增「协议写法」节**（Rust `pub trait Ops` / RPITIT `-> impl Future<Output = T> + Send` / `impl Ops for ()` / `#[path = "<入口主干>.i.rs"] pub mod api_gen;`；TS `export declare function/const/class`（成员 `public`、constructor 不写 `public`）/ `Promise<T>`（TS1040）/ `satisfies typeof apiGen.<名>` / `import type * as apiGen` / T1–T9）；三资产分工换协议口径（`api` 三态）；工具面 `archi_contract` 只提 `format`；实现侧须知不抄第二份
- [x] `archi_knowledge.rs` + `archi_knowledge_test.rs`：派生词表去 `ApiStatus::ALL`；needle 集随动（协议约定逐名在场 + schema 词汇零命中）；**体量四数（两处精确 `assert_eq!` + 两门限文案）按实测同批重冻**（MUST NOT 抬锚；超限压缩同段冗余表述，MUST NOT 删七段任一）
- [x] 同批随动（既有断言）：`sdk/tools_test.rs`（写闸六类用例）、`mount_test.rs`（五句 / 一值 / 三态 / `archi_check` 描述）、`archi_tool_test.rs`（退役动作 / 冲突 / 幂等 / 孤儿）、`archi_drift_view_test.rs`（两槽）、`preclose_test.rs`（载荷）

## 11 · 提示词语料（C11 · `crates/core/workflow/src/prompts/*.md` + 语料守卫）

- [x] `prompts/proposal-planner.md`：两条禁令换协议口径（MUST NOT 写 `.i.rs` / `.i.ts`、MUST NOT 调 `archi_contract`）；`api` 三态进登记预测；文档初稿句「导出名归协议文件」；工具矩阵不变（零 `archi_trace`）
- [x] `prompts/dev-design-planner.md` 与 `prompts/code-analyze-planner.md`：协议原生写法（`trait Ops` / `export declare` / 见证 / 接线 / 红线三句）；`api = "none"` 留白禁编造导出；`archi_contract(action = "format")` 刷头注释块且 MUST NOT 手改块内文本；写闸只查语法 + 命名、跨元素由 `archi_check` 报；零 `bootstrap` / `generate` / `.schema.json` / `schemaPath` / `generatedPath`
- [x] `prompts/implementation-generator.md`：契约纪律句五项（不改协议 / `archi_check` 逐条修 / 两条出路 / 继承协议类型先整读协议文件 / 红线）；零 `archi_contract`；「生成物」改「协议」；锁定句零 ASCII 子串 `archi`
- [x] `prompts/test-design-planner.md` + `test-design-evaluator.md` + `dev-design-evaluator.md` + `code-analyze-evaluator.md` + `code-review-evaluator.md`：契约资产核对对象换协议文件（留白 `api = "none"` 合法态）；接口面经 `archi_detail`；零协议语法教学、零 schema 词汇、零 `archi_contract`
- [x] 同批随动（既有断言）：`write/phase_table_test.rs`（prompt 文本断言：`.schema.json` / `x-function` / `x-class` / `$defs` / `$ref` / `bootstrap` / `archi_contract(action = "generate")` 零命中；`Ops` / `impl Ops for ()` / `#[path]` / `export declare` / `satisfies typeof apiGen` 逐名在场；工具矩阵；步序列断言 `Executor → ApiGenerate → ArchiCheck → Evaluator` 不变）

## 12 · 绑定重生成与守卫（C13 · `Desktop.GeneratedBindings` + `Desktop`；**前置于前端**）

> 次序：阶段 1 / 5（DTO 真身）与阶段 9（命令面）已落；本阶段再生的 `bindings.ts` 类型（`ArchiApiRef` 两字段 / `ArchiApiCheck` 三键 / `ArchiInterfaceAsset` 无 `categories` / `ArchiElement.api: string | null`）是阶段 13 前端改动的类型前置。

- [x] `pnpm run bindings:export` 再生 `bindings.ts` / `bindings.zod.ts`：确认 `archiApiFormat(root)` 包装在场、`archiApiGenerate` 零命中、`ArchiApiCheck` 三键、`ArchiApiRef` 两字段、`api: string | null`、`ArchiInterfaceAsset` 无 `categories`、`ArchiApiFindingKind` 12 值、`schemaPath` / `generatedPath` / `ApiStatus` / `mismatched` / `missing` 零命中；`bindings.zod.check.ts` 零 diff（生成物 MUST NOT 手改）
- [x] `packages/desktop/src/lib/ipc-contract.test.ts`：载荷语料换 `ArchiApiCheck` 三键、`ArchiApiRef` 两字段、`ArchiElement.api` 三态字符串、`ArchiInterfaceAsset` 无 `categories`（零新增判据语言）
- [x] `packages/desktop/src/lib/ipc.test.ts`：`structural.slice(9)` 断言 `['entryOutsidePath', 'duplicatePath']` → `['outsidePath', 'duplicatePath']`
- [x] `packages/desktop/src/app.test.tsx`：`ArchiModuleDetail` / `ArchiInterfaceAsset` / `ArchiElement` 夹具换形（`api` 两字段、删 `categories`、`api` 换 `null`/`"none"` 字符串）；实测 `src/lib/ipc.ts` 键遍历已覆盖 `archiApiFormat`（零改动确认）

## 13 · 前端架构视图（C12 · `packages/desktop/src/views/architecture/**`）

- [x] 整件删除：`lib/interface-detail.ts` + `lib/interface-detail.test.ts`（schema 第二解析面退役）
- [x] `lib/interface-snippet.ts`：`declarationPatterns` / `candidateNames` 按 native 重写（Rust op 在 `pub trait Ops { … }` 块内找 `fn <name>(` 行连同 `///` 注释块；TS op `export declare function|const <name>`；class `export declare class`；type `pub struct|enum|type` / `export interface|type`；reexport `pub use …::<name>;` / `export type { … <name> … } from '…'`）；删 `functionAlias` 与旧伴生名（`<C>Protocol` / `<C>Constructor` / `<F>`）；`extractItemSnippet(source, kind, name)` 签名不变
- [x] `components/dashboard/api-panel.tsx`：props `schemaPath` / `generatedPath` 合成单个 `apiPath`；`SummaryLayer` 删（`archi-api-shape` 零命中）、摘要改四组计数（`archi-api-summary` 保留）；四组 / 行序 / 依赖数 / 四态早退 / `abstract` 措辞换协议版
- [x] `components/dashboard/api-item-drawer.tsx`：删「属性 / 签名」页签（`archi-api-drawer-attributes` 零命中、`interface-detail` 依赖清零）；「类型代码」改读 `apiPath`（协议文件，经既有 `read_file` 懒读）；「被引用」逐字沿用
- [x] `components/dashboard/contract-panel.tsx`：上区两列（`unformatted` / `orphaned`）；下区 `category` 八组 chip（`protocol` 新组、`api` 换名、`constructor` / `schema` 零命中、数据派生零前端词表）；「整理格式」交互（二次确认三要素：改写 N 份 / 保留 M 份孤儿 / 非原子；成功后重跑检查 + toast 计数；并发禁用；模式权限：`incremental` 可写、`full` 只读提示「整理格式需开 change，或让左侧会话调用工具」）；`archiApiFormat` 调用
- [x] `components/dashboard/architecture-node.tsx`：`docFilesOf` 两路径（`contractPath` / `apiPath`（title「协议」）；`generatedPath` 分支删）；零 `api.status` 读取
- [x] `hooks/use-archi-module.ts` / `hooks/use-archi-api-check.ts`：消费新形状（`detail.api` 两字段 / `ArchiApiCheck` 三键）；触发纪律逐字不变
- [x] `lib/surface-items.ts`：仍读四数组；`categories` 随删（签名不变）
- [x] 同批随动（既有断言与夹具）：`lib/interface-snippet.test.ts`、`components/dashboard/api-panel.test.tsx`、`contract-panel.test.tsx`、`components/architecture-panel.test.tsx`、`architecture-view.test.tsx`、`components/model-info.test.tsx`、`hooks/use-archi-module.test.ts`（删 `categories` 六键透传用例）、`hooks/use-archi-api-check.test.ts`、`lib/surface-items.test.ts`——夹具换形（`api` 两字段 / `apiPath` / 无 `categories` / 三键 `archi_api_check`）；`archi_api_generate` 分发臂与调用计数改 `archi_api_format`；`archiApiGenerate` 零调用清单换 `archiApiFormat`

## 14 · 版本与收口（AC-11 / AC 复核）

- [x] `packages/desktop/package.json` `version` patch +1（唯一改动键）；确认 `tauri.conf.json` 仍 `"version": "../package.json"`；`src-tauri/Cargo.toml` 的 crate 版本行逐字不变
- [x] `archi_check` 全仓复读并记录读数：`errors` / `apiErrors` / `structuralErrors` 空；`apiFindings` 按 12 值词表重录到 change `reports/`（含 `apiMissing` / `apiUnfulfilled` / `docMissing` / `apiEntryMissing` / `protocolUnlinked`（未接线 23 元素各 1 条 S1 为预期）/ 两条协议闸按实测）；`schemaMissing` / `apiRefMissing` / `apiConstructorDeclared` 零命中；`apiWithoutPath` 换锚后的条数；`suppressed` 条数变化与成因（Q-6）；`artifacts.unformatted` 非空（25 份 `.i.rs` 头块未刷，Q-5 预期）与 `artifacts.orphaned` 实测，`passed` 不动
- [x] 零命中核对（各自射程）：`entryOutsidePath`（crate / bindings / 前端）、`ApiStatus`（crate 源 / bindings / 前端；`lib.i.rs` 的 25 份既有协议除外——其中 23 份未接线保留，2 份已接线已按 D-2 清）、`schemaPath` / `generatedPath`（bindings / 前端）、`mismatched` / `missing`（`ArchiApiCheck` / `archi_check` artifacts）、`apiConstructorDeclared` / `apiRefMissing`（枚举 / `ALL` / `as_str` / 豁免键表 / 语料）、`archi_api_generate` / `archiApiGenerate`（bindings 产物 / 命令面 / 前端）、`x-function` / `x-class` / `x-constructor` / `x-static` / `$defs` / `$ref` / `bootstrap`（prompt 语料与知识骨架）
- [x] 零改动面核对：`.dev-team/architecture/graph/model/*.toml`（`git hash-object` 与起点逐字相同）；`.dev-team/architecture/models/**`（35 份 `.schema.json` 全在盘且零改动、`.md` 零改动，`git hash-object` 与阶段 0 基线逐字相同——接口面留白 / 无可用契约：本 change 零契约资产落盘）；`.dev-team/architecture/config.json` 仅新增一条经用户裁决的过渡期 ignore（`Backend.Core.Archi` / `apiMissing`，见补记；其余条目零改动）；禁止修改四目录（`Backend.Core.Foundation` / `Backend.Core.Config` / `Desktop.Views.Changes`（除 Q-2 已批最小夹具例外：`change-detail-view.test.tsx` 只改夹具不改断言）/ `Desktop.Views.Changes.Flow`）；未接线 23 份 `.i.rs` 零改动；零新增 `#[path]` 接线
- [x] `git status --porcelain` 逐行销账：本清单 8 个有改动的模块分组文件 + `packages/desktop/package.json` + 本 change 目录（+ Q-2 例外若获准）；表外文件逐条对账（Q-1…Q-6）
- [x] 交接测试相位（只列面，不写用例）：`api/format.rs`（`protocol_addresses` 收录集 / `format_source` 幂等与坏块 / `plans` 缺盘不造 / `artifact_check` 两列）、`api/naming.rs`（`verify_protocol` 正反例：`Ops` / 有 `fn` 无 `pub trait Ops` / PascalCase·snake_case / TS `public` / 重名）、`api/extract/**`（实现导出集排除协议 / 协议声明集只读协议 / 见证与链接）、`scan/**`（读 `.i.*` / 地址索引 / resolver）、`api/check.rs`（12 值正反 / 两闸射程 / `protocolUnlinked` 三链接 / 求值序）、`drift/{report,config,mod}`（12 值 / 22 值 / 换锚）、`dto.rs`（三字段 / 两字段 / 三键 / 11 值）、`graph.rs`（`outsidePath` 三字段 / `duplicatePath` 三对象）、`edit/**`（warnings 六条换面）、`infra/archi`（`write_artifacts` 换源 / runner 换 `plans`）、`infra/agent`（写闸 / `archi_contract(format)` / `archi_check` artifacts / 知识 needle 与体量锚）、`workflow`（prompt 零旧词 / 协议约定逐名）、前端（`interface-snippet` native / `api-panel` 四组 / `api-item-drawer` 两页签 / `contract-panel` 两轴与整理格式 / `use-archi-api-check` 三键 / `surface-items` 四数组）、`ipc-contract.test.ts`（新载荷）
- [x] 静态条件交接：`cargo check` / `cargo clippy`（含已接线 2 crate 干净）、`pnpm check`（`vp check` + `knip`）、`pnpm run bindings:export` 零 diff；若 `knip` 报 `interface-snippet` 新辅助仅测试引用，说明抽屉没接上，回阶段 13 修

## 15 · 过期注释与文案清理（code-review 回溯轮 · C3 / C6）

- [x] `crates/core/archi/src/api/paths.rs`：第 150 行 doc 引用的退役名 `generated_path` 换现行 `api_path` / `api_rel`（退役名零命中）
- [x] `crates/core/archi/src/api/extract/mod.rs`：第 210 行 doc 的 `crate::api::bootstrap` 死引用换现行装配面
- [x] `crates/core/archi/src/drift/report.rs`：模块 doc 第 6–8 行「十一值」与第 428–431 行 `category` 八组注释（`signature` / `constructor` / `schema`）换 `api/check.rs` 现行八组（`entry` / `contract` / `relation` / `reexport` / `nesting` / `protocol` / `doc` / `api`）；改后经 `pnpm run bindings:export` 重导 `bindings.ts`
- [x] `crates/core/archi/src/drift/config.rs`：第 24 / 34 行「契约 `$defs` 生成」措辞换协议口径；第 343 行 arity 注释写反（实测单元素 10 值 / 成对 12 值）
- [x] `crates/core/archi/src/lib.rs`：第 31 / 36 行 `$defs` / 生成类型措辞换协议口径
- [x] `crates/core/archi/src/resolve.rs`：第 15 行 `$defs` 生成口径换协议口径
- [x] `crates/core/archi/src/trace.rs`：第 16 行 `$defs` 生成口径换协议口径（注释级，零行为改动）
- [x] `crates/infra/agent/src/sdk/preclose.rs`：第 144–151 行「三类生成物差异 / 空三列」换 `unformatted` / `orphaned` 两槽
- [x] `crates/core/orchestration/src/run/walker.rs`：`step_api_generate` 步 doc 与 `fix_prompt` 的 `.schema.json` 死指代与「契约生成」措辞换协议口径；`run/walker_test.rs` 文案断言随动
- [x] `crates/core/workflow/src/prompts/test-design-planner.md`：第 46 行「生成物（`.i.*`）… 禁入取数面」与同文件「测试面取协议文件」自相矛盾修正（协议文件是取数面）

## 实现相位补记（回溯重做）

- **已还原的禁改 / 零改动面**：`.dev-team/architecture/graph/model/*.toml`、两份 `lib.i.rs`、未接线的 23 份 `.i.rs` 与 `.dev-team/architecture/models/**`（含 35 份旧 `.schema.json`）本轮零改动；`src-tauri/src/lib.i.rs` 未被接线（零 `#[path]` 行）。
- **Q-2 裁决例外（用户批准的最小夹具例外）**：`packages/desktop/src/views/changes/change-detail-view.test.tsx` 只改夹具、不改断言（已获批并在此记明）。
- **恢复的 8 份既有 sidecar 测试**（未整件删除，含 mod 声明）：`api/check_test.rs`、`api/mod_test.rs`、`api/paths_test.rs`、`api/extract/check`（`extract/mod_test.rs` / `rust_test.rs` / `ts_test.rs`）、`drift/mod_test.rs`、`infra/archi/src/runner_test.rs`——断言按新契约（协议三态 / 12 值判据 / `api_path`·`api_rel` / 词表 10↔12）重录；`api/extract/**` 与 `api/paths_test.rs` 的源码自证计数按新文件清单（`contract.rs` / `schema.rs` / `emit/*` / `diff.rs` / `render.rs` 退役）重录。
- **未完成（交后续相位 / 桌面端）**：
  - `tests/corpus/drift/**` 的 4 个旧 `.schema.json` 夹具（`api-class-missing` / `api-class-ref` / `api-internal-def` / `api-protocol-map`）已删 schema 文件，但**协议夹具与金样快照（`expected/*.json`）尚未重录**——须经 `DESKTOP_GOLDEN_REWRITE=1` 重写（`modelHash` 与文案不可手推）；`DRIFT_CASES` 的 `api_findings` 计数随之对拍。
  - `write/phase_table_test.rs` 的 prompt 文本断言仅部分随动（`implementation-generator` 契约纪律句 / 两份 planner 协议写法句已改；其余旧词 needle 待按实测清理）。
  - 编译自证 / `cargo clippy` / `pnpm check` / `bindings:export` 零 diff 与零命中核对（阶段 14 / 15）未执行（agent 内不跑门禁脚本）。
- **架构漂移门禁（反馈第 1 轮 · 未收敛）**：门禁报 `status=errors / 0 条违例 / 扫描 441 文件`（报告 `reports/archi/20261223T1250098088191Z.json`），但报告 `apiFindings` 的词表是 `schemaMissing` + 旧 `apiMissing`（「接口定义 … `.schema.json` 声明了 … 但代码导出集里没有实现」）——本变更 `api/check.rs` 只有 12 个新词、`schemaMissing` 已不存在 ⇒ 跑门禁的桌面端二进制是变更前构建（主仓 `target/debug/dev-team.exe`，12-21），读的却是本工作树。唯一 error 档条目 = `Backend.Core.Archi` 旧 `Archi.schema.json` 声明了本变更已删除的 10 个退役类型（`ApiStatus` / `ArtifactDiff` / `BootstrapDrafts` / `CommonRule` / `Contract` / `ContractOp` / `EmitTarget` / `ExportKind` / `ModuleRef` / `OpReexport`）；另一条 `Backend.Shell` 的 `archi_api_generate` 已按 unresolved 降级为 warn。新 checker 不读 `.schema.json` ⇒ 该两条不会产生。
- **用户裁决与拦截**：用户选 A（只把 `Backend/Core/Archi.schema.json` 清成留白 `{"$defs": {}, "properties": {}}`，其余 34 份与模型 / 配置零改动），但 `.dev-team/architecture/models/**` 在本相位受相位锁保护，`write` 被拒（文件 197 599 B 原样未动、`.dev-team` 零改动）⇒ 本轮未能落盘，交用户在本相位之外处置（架构页会话 / 数据清理 change，或用本变更编译出的桌面端重跑门禁）。
- **门禁第 2 轮（同一份旧二进制报告）**：`reports/archi/20261223T1451187031761Z.json` 除时间戳外与上轮逐字相同（`schemaMissing` 21 / 旧语义 `apiMissing` 2 / 旧 `apiUndeclared` 4，唯一 error 档仍是 `Backend.Core.Archi` 那条旧 `apiMissing`）。用户裁决改落「C（最小数据面）」：在 `.dev-team/architecture/config.json` 的 `ignore` 末尾追加**唯一**一条单元素锚点过渡期债务——`element = "Backend.Core.Archi"`、`checks = ["apiMissing"]`、附 reason（写明旧 schema 是死文件、新判据不读它、该元素协议 `lib.i.rs` 在盘 ⇒ 新 `apiMissing` 不会对它产生、回收条件）。相位锁只锁 `graph/model/**` 与 `models/**`，`config.json` 不在锁内 ⇒ 本次改动可落盘；其余数据面（35 份 `.schema.json` / 模型 / 34 份其他资产）仍零改动。
- **同批随动（既有断言）**：`crates/core/archi/src/drift/config_test.rs` 的 `本仓看护配置成对条目均带检查项与理由` 改为「锚点恰一种形态（成对 `from` + `to` 或单元素 `element`）」并断言单元素锚点条目**恰一条**且是 `Backend.Core.Archi` / `["apiMissing"]`（不扩大到别的检查项）。

## 实现相位补记（回溯重做 · 收尾轮）

- **上一轮「未完成」三项已在本轮补齐**：
  - `tests/corpus/drift/**`：4 个旧 `.schema.json` 夹具（`api-class-missing` / `api-class-ref` / `api-internal-def` / `api-protocol-map`）已删 schema 文件并换「协议 i 文件在盘 / 缺席」两态（新增 `repo/src/mod/mod.i.rs` / `mod.i.ts`）；`expected/*.json` 17 份经 `DESKTOP_GOLDEN_REWRITE=1` 重录，`golden_test.rs` 18 条断言全绿（含 `二次判定幂等` / `渲染面确定性与重写开关` / `判定语料快照对拍与显式重写闸`）。
  - `write/phase_table_test.rs`：prompt 文本断言全量随动（181 条用例全绿）——协议/契约口径换面（`协议文件` / `协议写一件` / `空协议` / `协议文件是手写真相` / `登记定稿 + 协议文件 + 模块文档 + 生成物` / `协议写法` 三约定 / `T10`·`T11` 判据换协议面），`ApiStatus::ALL` 类旧词零命中；零字段值长表判据收紧为「`- ` 起首的 `键 = 值` 行」（协议写法行里的 `#[path = …` 不再误伤）。
  - 编译 / 静态自证已执行并留痕（下条）。
- **编译与静态条件自证**：`cargo fmt --all -- --check` 干净；`cargo clippy --workspace --all-targets` **0 warning / 0 error**（清掉 7 条测试侧告警：未用常量 `GENERATE_PROTOCOL_RS`、未用 helper `protocol_relative` / `write_schema` / `repo_root` / `TempDir::write`、未用 `std::future::Future` 导入、单元素 `for` 循环）；`cargo test --workspace` 全绿（含 `golden_test` 18 / `archi` 104 / `orchestration` 845 / `workflow` 684 / `dev-team` 815 + 210 / `archi-runtime` 157 等）；`pnpm run bindings:export` 重跑零 diff（`bindings.ts` md5 前后一致）；`pnpm run client:check`（`vp check --fix` + `knip`）通过；`pnpm run client:test` 132 文件 / 4228 用例全绿。
- **本轮同批随动（本轮新改的既有断言）**：
  - `sdk/mount_test.rs`：`archi_contract` 参数面换「封闭一值 `format` + 无 `element`」、描述要点换协议面（缺盘不造 / 孤儿协议 / `git status` / 整批零写盘）、`archi_detail` 描述针换「接口的唯一凭据是协议文件（.i.rs / .i.ts」。
  - `sdk/archi_drift_view_test.rs`：`artifacts` 两列（`unformatted` / `orphaned`）键集与同源断言；`apiErrors` / `apiWarnings` 分槽夹具换 `apiUnfulfilled`（P3）。
  - `sdk/archi_tool_test.rs`（102 条全绿）：`archi_contract` 全组换 `format` 语义（应写集 = 收录集 × 在盘协议；缺盘不造 / `api = none` / `path` 空 三成因零产出；冲突整批零写盘且 `reason` 取规则文案；端口 `Err` 原文透传零重试）；`archi_detail` 组换协议声明集四数组（`ops` / `classes` / `types` / `reexports`）+ `reexportedAs` 由祖先协议 `pub use … as …` 派生；element 写组 `api: "declared"` → `"none"`、`outsidePath` 形态夹具换目录形态、warnings 断言接受既有 `noPath`。
  - `src/bindings/mod_test.rs`：命令名 `archi_api_generate` → `archi_api_format`（包装名 / invoke 名 / 三表 / 清单登记面）、`ArchiInterfaceAsset` 九键（`categories` 退役并加零命中反锚）、`ArchiApiFindingKind` 十二成员（`apiRefMissing` / `apiConstructorDeclared` / `schemaMissing` 入退役组）。
  - `src/commands/archi/mod_test.rs`：`archi_api_check` 三键键集与两列边界；`format` 写后复检两列全空；api 两字段（`contractPath` / `apiPath`）；试点用例换协议形态（`#[path]` 接线 + `impl Ops for ()` 见证 + 实现在盘）；任务失败文案换「协议检查任务失败」；`format` 写失败改只读协议文件造错。
  - `core/orchestration/src/port_test.rs`：`ArchiCheckRunner` 段界锚换「协议格式整理缝」。
  - 前端：`contract-panel.test.tsx`（错误块判据改 `data-testid` + 文案子串、确认按钮取实名「提交」并改 `fireEvent.click`）、`ipc.test.ts`（三键夹具与两列边界）、`ipc-contract.test.ts`（`ArchiInterfaceAsset` 九键 + `categories` 零命中）、`use-archi-api-check.test.ts`（三键透传）、`architecture-panel.test.tsx`（`apiCheck` 两列夹具、文档段页签「文档 / 协议」两形态、`archi-contract-format`、协议空态文案、公共面 `api` 两字段）、`model-info.test.tsx`（`api` 两字段 + `archiApiFormat`）。
- **零命中核对（各自射程，本轮实测）**：`entryOutsidePath`（仅余 `graph_test.rs` 两处说明性注释，无代码/线词命中）；`ApiStatus`（crate 源零命中——`dto_test.rs` / `vocabulary_test.rs` 两段残留注释已删、`archi_tool_test.rs` 只剩零命中反锚）；`schemaPath` / `generatedPath`（bindings 与前端零命中，前端夹具已换 `apiPath`）；`mismatched` / `missing`（`ArchiApiCheck` / `archi_check` artifacts 面零命中）；`apiConstructorDeclared` / `apiRefMissing`（仅剩退役反锚）；`archi_api_generate` / `archiApiGenerate`（命令面 / bindings / 前端零命中；未接线 23 份 `.i.rs` 内的旧名按 D-26 保留原文）；`x-function` / `x-class` / `x-constructor` / `x-static` / `$defs` / `$ref` / `bootstrap` / `.schema.json`（prompt 语料与 `archi-knowledge.md` 全零命中）。已接线 `crates/core/archi/src/lib.i.rs` 的过旧 doc（「`archi_api_generate` 出参」）换 `archi_api_format`。
- **零改动面核对（本轮实测）**：`.dev-team/architecture/graph/model/*.toml` 零改动；`.dev-team/architecture/models/**` 零改动（`git status` 该路径 0 行，35 份 `.schema.json` 与 `.md` 原样）；`.dev-team/architecture/config.json` 仅上轮那条单元素过渡期 ignore；禁止修改四目录零改动（`views/changes/change-detail-view.test.tsx` 为 Q-2 已批夹具例外）；未接线 23 份 `.i.rs` 零改动；零新增 `#[path]` 接线（仍 2 份）。
- **`git status --porcelain` 销账**：193 条（144 修改 / 43 删除 / 6 新增未跟踪），分布在 `crates/core/archi`（125：含 43 项退役面删除与 1 新建 `api/format.rs`）、`packages/desktop/src`（23）、`crates/infra/agent`（15）、`crates/core/workflow`（12）、`crates/infra/archi`（6）、`crates/core/orchestration`（4）、`src-tauri/src`（命令面 / 绑定面 5）、`packages/desktop/package.json`（版本 +1）、`.dev-team/architecture/config.json`（上轮裁决条目）、`openspec/changes/retire-schema-json-for-native-protocol/`（本 change 目录）——表外文件零。
- **交接测试相位面**：见阶段 15 清单（不变）；本轮补齐的断言以 `cargo test` / `pnpm test` 全绿为实测出口。

## 实现相位补记（回溯重做 · 缺口补齐轮）

- **唯一缺口补齐**：`crates/infra/archi/src/runner.rs` §"失败态处置提示" doc（登记层 scope 名清单）与 `const FIX_HINT` 登记段里沿用旧 `FixScope` 名的 `schema` 同批换 `api`（随 `FixScope::Api`，`as_str` 线词 `api`）；`crates/infra/archi/src/lib_test.rs` 的 `REGISTRY_SEGMENT` 断言常量同批换 `api`（仍六项：`entry / path / apis / types / api / doc`）。该 crate 测试实测：`cargo test -p archi-runtime` → 46 passed / 0 failed（含 `反馈文本登记段为六项清单` 与 `处置提示单源两段锚`）。
- **共享字面量留存（裁定）**：`crates/core/orchestration/src/protocol/prompt.rs:131` 的写权分工登记类清单（`登记类（entry / path / apis / types / schema / doc）`）与 `prompt_test.rs` 对应断言**不改口**——该文件属 `Backend.Core.Orchestration.Protocol`（本变更 11 模块清单之外、不在提案模块全集内）；本变更 spec 射程仅 `runner.rs` 的 `FIX_HINT` 与 workflow 14 份角色 md（后者实测零命中该清单）⇒ 该共享字面量作为已知残留明示留档。
- **次要随动**：`packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx` 的私有摘要组件 `SummaryLayer` 按 design（「`SummaryLayer` 随 `categories` 删、摘要改四组计数」）更名为 `Summary`，行为与 `data-testid="archi-api-summary"` / `archi-api-group-count` 逐字不变（`archi-api-shape` 仍零命中）。

## 设计定稿补记（回溯重做 · 设计定稿轮）与下游待清

> 本轮回溯原因以 `design.md` 为主：设计相位落三处定稿，并把**下游 implement 待清项**列成本节清单；三项定稿均已在上文阶段条目与 `design.md` 同批补记。

### 设计定稿补登（实现轮已落地，本轮补登记）

- [x] **① 文件表补登（`Backend.Core.Archi`）**：`design.md` 变更清单补入 `crates/core/archi/src/resolve.rs`（`ResolveGaps.schemas` / `generated` → `protocols`；`ResolveAssetFiles` / `ResolveAssets` 的 `schema` / `generated` 桶 → `protocol`；`element_facts` 的 `schema` / `generated` 缺口并为 `protocol` 一条）、`resolve_test.rs`、`search.rs`（doc 检索第二条固定规则换协议文件 `api_rel`）、`search_test.rs`、`relation.rs`（删契约投影分支，`drift::edge_used_for(&edges)` 直判）；同批补登其余随动测试行：`diff_test.rs` / `suggest_test.rs` / `tree_test.rs`、`crates/infra/archi/src/report_test.rs`、`crates/infra/agent/src/sdk/runner_test.rs`（**本轮回溯补正**：`resolve.rs` / `search.rs` / `relation.rs` 三处行为改动已落成阶段 5 的正式实现任务、`edge_used_for` 入参随动落阶段 6——本条只作历史补登）
- [x] **② 过渡期 ignore 补记（D-9）**：`design.md` 的数据面行 / 无归属行 / D-9 / Q-6 已补记 `.dev-team/architecture/config.json` 的唯一裁决例外（`element = "Backend.Core.Archi"`、`checks = ["apiMissing"]`、附 reason 与回收条件）；与上文「实现相位补记（回溯重做）」（门禁第 2 轮）所记一致
- [x] **③ 已接线元素协议类型声明并入实现导出集（D-8）**：`design.md` C3 / C5 / 公共函数表 / AC-5 落点与上文阶段 3 / 阶段 5 已补记裁定——`extract` 抽取面仍排除协议文件；装配面 `api/mod.rs::load_contracts` 对 `wired` 为真的元素把协议声明集里的非 `Function` 符号并入实现导出集（`pub trait Ops` 方法 / 见证 / 常量 MUST NOT 并入；未接线元素不并入；否则 `core/archi` 153 + `infra/archi` 2 份协议类型全量 `apiUnfulfilled`，与 AC-5「读数稳定」相悖）

### 下游 implement 待清（死代码与过期描述）

- [x] **死代码 · `extract/mod.rs` 五函数**：删 `crates/core/archi/src/api/extract/mod.rs` 的生产零调用者函数（`normalize_signature` / `signature_of` / `schema_type` / `nullable_breakdown` / `render` 及其仅被它们消费的私有辅件 `nullable_inner` / `ref_name` / `is_null_schema`）；引用它们的既有断言同批随动清理（含 `api/extract/mod_test.rs`）
- [x] **死代码 · `is_identifier`**：删 `crates/core/archi/src/api/naming.rs::is_identifier` 与 `crates/core/archi/src/lib.rs` 的再导出（`pub use api::naming::{...}`）；引用它的既有断言 / 源码自证用例（`lib_test.rs` / `api/paths_test.rs`）同批随动，`api/paths.rs:206` 的提及一并清
- [x] **死代码 · `is_blank`**：删 `crates/core/archi/src/api/extract/mod.rs` 的 `ProtocolSet::is_blank`（零调用者）
- [x] **过期描述 · `api/extract/mod.rs:1-31`**：模块 doc 的退役词汇（`bootstrap` / `contract::is_constructor` / `emit` / `schema_type` / 旧两套事实源表述）换协议口径（协议声明集 + 实现导出集 + 判据汇合）
- [x] **过期描述 · `mount.rs:333`**：`crates/infra/agent/src/sdk/mount.rs` 的 `archi_detail` 工具描述里「接口的键名摘要 + categories + 判读」的 `categories`（已删字段）换协议声明面措辞
- [x] **过期描述 · `code-review-evaluator.md:32`**：`crates/core/workflow/src/prompts/code-review-evaluator.md` 的 `categories` 换协议面口径
- [x] **过期描述 · `drift/config.rs:13`**：`crates/core/archi/src/drift/config.rs` 的「`ArchiApiFindingKind` 十一值」→ 十二值（22 = 漂移 10 + 契约 12）
- [x] **过期描述 · `ts.rs:1694`**：`crates/core/archi/src/api/extract/ts.rs` 的 `protocol_is_async`（doc 写 `Promise<T>`、实现认任意 `TSTypeReference`）按协议约定对齐口径
- [x] **过期描述 · `paths.rs:311`**：`crates/core/archi/src/api/paths.rs` 的 `directory` doc「`<叶段>.md` / `.schema.json` 的 base」换协议面表述（`models` 只住 `.md`；协议随入口同级）
- [x] **过期描述 · `search.rs:11`**：`crates/core/archi/src/search.rs` 的 `SearchOutcome.doc` doc「在盘 `<叶段>.md` ∪ 在盘 `<叶段>.schema.json`」→ 在盘 `.md` ∪ 在盘协议文件

## 实现相位补记（回溯重做 · 下游待清轮）

- **下游待清 10 项全部落盘**（死代码三项 + 过期描述七项）；顺带删掉同批成为死代码的 `NullableBreakdown`（`pub(crate)`，随 `nullable_breakdown` 离场）与 `Position`（`schema_type` 的入参枚举，零消费者）、`extract/mod_test.rs` 的 `symbol` / `param` 夹具与 `branch_schema`（仅被退役用例消费）。
- **两份已接线 `lib.i.rs` 的编译必需最小修复**（AC-11「已接 2 份按编译需要的最小修复」例外）：本轮起点该两份被还原为生成物形态，与现行实现合并即 43 条编译错（`core/archi`）——`ArchiApiFindingKind` 旧 11 值 vs 代码 12 值、`FixScope` 无 `Api`、`ResolveAssets` / `ResolveAssetFiles` / `ResolveGaps` 仍是 `schema` · `generated` / `schemas`（实现已换 `protocol` / `protocols`）、`IsIdentifier` 见证指向已退役的 `is_identifier`；`infra/archi` 侧协议侧 `new()` 与实现侧 `LocalArchiCheck::new` 重复定义（E0592）。同批按 A 形态收敛（两份协议文件一致）：
  - `crates/core/archi/src/lib.i.rs`：ops 段换 `pub trait Ops`（10 个方法声明）+ `impl Ops for ()`（转发 `super::…`）；退役类型删除（`ApiStatus` / `Contract` / `ContractOp` / `ExportKind` / `OpReexport` / `CommonRule` / `ArtifactDiff` / `BootstrapDrafts` / `EmitTarget` / `ModuleRef`）；`ArchiApiFindingKind` 换十二值、`FixScope::Schema` → `Api`、`Resolve*` 三处字段换 `protocol` / `protocols`、`ArchiApiRef` 两字段（`contract_path` / `api_path`）、`ArchiElement` / `ArchiElementBrief` / `Element` / `ElementSpec` 的 `api` 换 `Option<String>` 三态、`ArchiApiCheck` 三键（`meta` / `unformatted` / `orphaned`）、`ArchiInterfaceAsset` 删 `categories`、`ApiSymbol` 补 `Eq`；同步删掉实现侧已退役的 `Position` 声明
  - `crates/infra/archi/src/lib.i.rs`：A 形态重写（`pub trait Ops` 一件 + `impl Ops for ()` 见证；两类型声明保留，构造器只在实现侧）
- **数据面其余仍零改动**：未接线 23 份 `.i.rs`、35 份 `.schema.json`、`models/**/*.md`、`graph/model/*.toml` 均零改动；零新增 `#[path]` 接线（仍 2 份）。
- **同批随动（既有断言）**：`lib_test.rs`（`is_identifier` 退役：`契约op回归` / 删 `is_identifier形态越界` / 两条出口面字面量 / naming 签名清单；`ArchiInterfaceAsset` 描述换协议声明面口径 + `categories` 零命中反锚）、`api/paths_test.rs`（`协议命名闸与路径判据各守一侧`）、`api/extract/mod_test.rs`（退役用例与夹具清理、`ApiType十变体与ApiSymbol字段面` 的字面量计数按实况改零命中）、`api/extract/rust_test.rs`（`rust侧类型词汇同源且零短形拼装`）、`sdk/mount_test.rs`（`archi_detail描述协议声明面句`）。
- **静态自证（本轮实测）**：`cargo fmt --all -- --check` 干净；`cargo clippy --workspace --all-targets` 0 warning；`cargo test --workspace` 全绿（`archi` 1394 + golden 18 + vocabulary 18、`archi-runtime` 49、`agent-runtime` 1413、`orchestration` 845、`workflow` 687、`dev-team` 815 等）。
- **已知残留（不在本轮清单内，留档）**：`crates/core/archi/src/api/extract/{rust.rs,ts.rs}` 与 `api/paths.rs` 的 doc 仍述及 `bootstrap` / `emit`（退役词汇，非判据面零命中射程）；`crates/core/orchestration/src/protocol/prompt.rs:131` 的登记类六项清单含旧 `schema` 名（上一轮已裁定留档）。

## 实现相位补记（回溯重做 · lib.i.rs 声明副本清 schema 残留轮）

- **五处清单全部落盘**（`crates/core/archi/src/lib.i.rs`）：
  - ① 头注释三行换「协议（手写真相，只声明不实现）」口径（接线写法 / 实现侧 `pub fn` / E0053·E0308），退役「生成于 archi-api 0.1.0 · common.json … 勿手改」。
  - ② `ApiCheckInput` 与 `ApiSnapshot` 的 `schemas: BTreeMap<String, serde_json::Value>` 换 `protocols` / `protocol_rel` / `wired`（五表：`protocols` / `protocol_rel` / `symbols` / `doc_present` / `wired`，对齐 `api/mod.rs::load_contracts` / `ApiCheckInput`）。
  - ③ `ApiMeta.schema_uri` 删除（D-3；`commonDigest` 源改为头注释常量 + 规则标识）。
  - ④ `ArchiApiFinding.category` 八值换 `entry` / `contract` / `relation` / `reexport` / `nesting` / `protocol` / `doc` / `api`（对齐 `api/check.rs::category_of`）。
  - ⑤ `ArchiApiWriteOutcome` 换 `archi_api_format` 出参口径；`ArchiAssetSet.interface`、`SearchOutcome.doc`、`ArchiApiCheck`、`ArchiApiMeta`、`ArchiInterfaceAsset`（`path` / `reexportedAs`）、`ArchiReexportAlias.name`、`ArchiElement.doc`、`ArchiModuleDetail`、`Element.doc`、`ApiError`（四变体 doc）、`CheckError::Syntax`、`ArtifactWriter` / `GeneratedFile`、`FixTarget::Registry`、`OwnerIndex`、`ResolveMatch`（`via` / `matched`）、`ResolveElement.gaps`、`ResolveReport`（三类 / 五类）、`ArchiDriftKind::ApiWithoutPath`、`IgnoreRule` / `ArchiDriftSuppressedEntry`（22 值 / 十二值）、`EntryForm` / `EntryState`、`ApiParam` / `ApiSymbol` / `Visibility`、三处 `$defs` 说明句、`ArchiApiFindingKind` 词汇变更句（去 `schemaMissing`）一并换协议口径；`EmitTarget` 提及清零。
- **主库卫生**：`lib_test.rs` 的 lib.i.rs 断言 needle（`pub trait Ops` / `impl Ops for ()` / 退役类型零命中 / `pub throw: Option<ApiType>,` / `pub reexported_as: Vec<ArchiReexportAlias>` / `四个名字数组即定义` / `categories` 零命中 / `apiRefMissing` 零命中）复核逐条仍成立；`crates/infra/archi/src/lib.i.rs` 已是 A 形态（本轮未动）。
- **未执行**：编译 / `cargo clippy` / 零命中核对由桌面端执行（agent 内不跑静态门禁）。

## 实现相位补记（回溯重做 · `is_legacy_alias` 判据收紧轮）

- **唯一改动**：`crates/core/archi/src/api/extract/rust.rs::is_legacy_alias` 的 `Type::Path` 分支——原判据「右侧路径不含 `api_gen` 段即旧载体」会把单段本地类型别名（`pub type Alias = u32;`）误杀（`load_contracts_d8已接线rust并入协议类型` 断言 `pub type Alias = u32;` 未并入实现导出集，与 design C3 / D-8「协议 `pub type` = type、非 Function 符号并入导出集」相悖）。收紧为**新判据** `is_cross_element_path`：只把 `crate::` / `super::` / `self::` 起首的**多段**路径（旧载体真实形态 `pub type AskDescription = crate::ask::Description;`）判为旧载体跨元素转出别名；`BareFn` 分支（带同名见证的 `pub type <F> = fn(…)`）逐字不变。本地 `pub type Alias = u32;` / `pub type Names = Vec<String>;` 照常进协议声明集。
- **顺带**：`protocol_type` 的 doc 行（「协议声明项（`pub struct/enum/type`）的符号形。」）原被挂在 `is_legacy_alias` 头上，移回 `protocol_type`。
- **零外溢**：25 份在盘 `.i.rs` 的 `pub type` 只有 `fn(…)` 与 `crate::…` 两形态（实测 `pub type` 无非 fn / 非限定路径项）⇒ 23 份未接线协议与语料夹具的读法零变化；两份已接线 `lib.i.rs` 无 `pub type`。
- **测试侧与设计不动**（按回溯结论）：`api/mod_test.rs` 的 D-8 三条用例按原样成立；未跑编译 / 测试门禁（由桌面端执行）。

## 实现相位补记（回溯重做 · 陈旧文案与死引用清理轮）

- **落盘的 14 组清单**（全部为实现面注释 / 文案 / 死引用；形状与行为零改动，唯二例外是两处用户可见文案与一处生成物再生，见末两条）：
  - `crates/core/archi/src/dto.rs`：`ArchiApiMeta` doc 删 `schemaUri` / `common` 规则表旧述与已退役的 `api::short_digest` 指代；`ArchiElement.doc` 与 `ArchiModuleDetail.doc` 的 `declared`（旧 `ApiStatus` 词）换三态口径（省略 / `"none"` / 路径）；`ArchiModuleDetail.api` 「接口状态与三条路径」换两字段口径；`ArchiReexportAlias.name` 的 `$defs` 名换成「类型名」；三处内联容器「不进 `$defs`」换「不另立具名类型」；`module_detail` 内三处「接口状态 / 接口读键名」注释换协议声明面。
  - `crates/infra/agent/src/compose.rs`：锁面 doc 的「契约资产（`.schema.json` + `.md`）」换模型声明与模块文档，`apiMissing` 由「声明有、实现无的 `error`」改「应有协议地址而协议文件不在盘的 `warn`」；「生成物的渲染输入只有 schema」换「协议文件在契约写权相位起草」；协议文件不在锁面的理由随换。
  - `crates/infra/agent/src/{lib.rs,sdk/runner.rs,sdk/archi_tool.rs,sdk/mount.rs,sdk/tools.rs}`：「生成物写盘端口」→「协议写盘端口」、「`archi_contract(generate)`」→「`archi_contract(action = "format")`」、「一契约产物写」→「一协议格式写」。
  - `crates/infra/agent/src/sdk/protect/reason.rs`：契约相位锁串的政策句「接口定义（.schema.json）与模块文档（.md）」→「架构契约资产（模块文档 .md）」（`.schema.json` 已停读停写，`models/**` 只住 `.md`）；同批随动 `reason_test.rs` / `compose_test.rs` 三处断言串。
  - `crates/core/workflow/src/write/phase_table.rs`：code-analyze 步序列 doc 的「dev-design 的契约生成」→「协议格式整理」。
  - `crates/core/orchestration/src/{state.rs,port.rs}`：`ChangeStepKind::ApiGenerate` 的「契约生成工具步（确定性生成一轮）」→「协议格式整理工具步（整理一轮）」（**该 doc 出线进 `bindings.ts`**）；`ArtifactGenerateOutcome` 的「四类跳过形态」旧计数去掉类别数。
  - `crates/infra/archi/src/runner.rs`：模块 doc 的「契约生成——渲染 → 写盘」→「协议格式整理——规则管道 → 写盘」。
  - `crates/core/archi/src/api/extract/{mod.rs,rust.rs,ts.rs}`：`bootstrap` 死引用（「bootstrap 起草 / 剪枝 / 逐文件面 / 名单」）全部换判据 / 协议口径；`extract/rust.rs:1584` 的 `$defs` 名字来源与三处 `x-constructor` / `x-function` 换协议口径；`is_constructor(name)` 死引用换「按名字 `new` 判」。
  - `crates/core/archi/src/api/paths.rs`：`bootstrap` 唯一入口句、`emit::ts::ts_string_literal`（两处）、`contract::verify`、`schema::verify_closed_vocabulary` 死引用换现行单点（`naming::verify_protocol` / 字符串字面量）；「生成物种类 / 生成物面 / 落点 / 生成面」prose 换协议地址口径（标识符 `GeneratedKind` / `generated_kind` / `generated_rel` 按 design C2 保留）。
  - `crates/core/archi/src/scan/{owner.rs,mod.rs}`：归属单点与历史残留句的「生成物」→「协议文件 / 协议地址」；`extract/rust.rs` 三处、`extract/ts.rs` 一处、`drift/report.rs` 一处、`drift/mod.rs` 一处同类 prose 随换（`report.rs` 的「生成物再生」改「绑定再生」）。
  - `crates/core/archi/src/{resolve.rs,trace.rs}`：「不读 schema 内容」→「不读协议正文」；`drift/mod.rs` 的 `CheckError::Config` / `Syntax` doc 去掉「契约 schema JSON」「契约资产结构非法」（`lib.i.rs` 同句同批对齐）。
  - `crates/core/archi/src/api/mod.rs`：`meta()` doc 的「`common.json` 随渲染器退役」换「映射规则资产随渲染器退役，摘要源已换头注释常量 + 规则标识」。
  - `packages/desktop/src-tauri/src/commands/{change_flow,exec,env}/mod.rs`：「生成物写盘端口」→「协议写盘端口」、`specta 生成物` → `specta 绑定`、「契约生成」→「协议格式整理」。
  - 前端注释：`contract-panel.tsx`（「生成物头注释 / 生成物差异」）、`use-archi-api-check.ts`（「生成物新鲜度 / 三类差异」）、`lib/surface-items.ts` 与 `lib/surface-usage.ts`（`schema` 的 `$ref` 死引用）换协议口径。
- **绑定再生（本轮执行）**：`pnpm run bindings:export` 跑通（`export-bindings` 编译链 + `bindings:zod-check` `tsc --noEmit` 干净），`bindings.ts` / `bindings.zod.ts` 再生——实测起点仍是旧产物（`archiApiGenerate` / `ApiStatus` / `mismatched` / `missing` / `schemaPath` / `generatedPath` / `entryOutsidePath` 一并在盘），再生成后旧词全零命中、`archiApiFormat` 与 `ArchiApiCheck` 三键 / `ArchiApiRef` 两字段 / `ArchiElement.api: string | null` / 12 值词表 / 无 `categories` 全在位；`bindings.zod.check.ts` 零 diff。
- **未执行**：`cargo check` / `cargo clippy` / `cargo test` / `pnpm check` / `pnpm run client:test`（agent 内不跑静态门禁与测试，由桌面端执行）；`archi_check` 复读同交桌面端。

## 实现相位补记（回溯重做 · 协议副本对齐轮）

- **`crates/core/archi/src/lib.i.rs` DTO 形状对齐**：`ArchiDiagnosticKind` 第十值 `EntryOutsidePath` → `OutsidePath`，其 doc 与同枚举 `DuplicatePath` doc 按「三字段（`path` / `entry` / `api`）越界 / 三对象（根 / 入口 / 协议地址）重复」口径对齐 `dto.rs` 真身（线词 `outsidePath` / `duplicatePath` 不变）。
- **同批清理说明性注释**：`graph_test.rs` 两处注释的 `entryOutsidePath` → `outsidePath`。
- **零命中复核**：`EntryOutsidePath` / `entryOutsidePath` 在 `src-tauri/crates`、`src-tauri/src`、前端 `src/**` 与 `bindings.ts` 均零命中。
- **未执行**：`cargo check` / `cargo clippy` / `cargo test` / `pnpm check` / `archi_check` 与 `pnpm run bindings:export` 零 diff（agent 内不跑静态门禁与测试，由桌面端执行；本处只改协议副本的枚举变体名与注释，未触及生成链输入）。

## 实现相位补记（回溯重做 · 五处文案/断言随动轮）

- **五处清单全部落盘**（均为文案 / 断言随动，零形状与零行为改动；仅 `lib.i.rs` 声明副本一处 doc 换协议口径）：
  - ① `crates/infra/agent/src/compose.rs`：锁函数成因注释重排（`判据在 \`implement\` 内` 断行后「不再可自愈」连成同一行），`compose_test.rs` 的逐字锚 `不再可自愈` 恢复命中。
  - ② `crates/infra/agent/src/compose_test.rs`：锁面 doc 锚随 `compose.rs` 换协议口径——`doc.contains("协议文件（`.i.rs` / `.i.ts`）")`（用例更名 `锁面陈述只述协议文件且零索引字面`），「锁面恰两条」「零 `INDEX`」「零索引」三条断言逐字保留。
  - ③ `crates/infra/agent/src/sdk/tools_test.rs`：三写构成断言随 `tools.rs` 改「五只读 + 三写：两模型写 + 一协议格式写」（用例 doc 两处「一生成物写」同批换口）。
  - ④ `crates/core/archi/src/lib_test.rs`：`源码doc与schema描述同文` 的 `ApiSymbol.throw` 不再对照停读停写禁改的旧 `.schema.json`（其 description 仍带退役 schema 词汇）——`pairs` 减为三项，另立协议口径断言：源码 doc 含「构造器不写 `throw`」且零 `x-constructor`、`lib.i.rs` 声明副本与源码 doc 逐字同文；`crates/core/archi/src/lib.i.rs` 的 `throw` doc 同批换「构造器不写 `throw`」（`api/extract/mod_test.rs:1378` 说明性注释的旧 `x-constructor` 指代一并换口）。
  - ⑤ `crates/core/archi/src/scan/owner_test.rs`：`OwnerVia::Generated` 的源码锚随 `owner.rs` 改「协议地址恒等命中（`.i.*`）」。
- **未执行**：`cargo test` / `cargo clippy` / 覆盖率复跑（agent 内不跑静态门禁与测试，交桌面端执行）。

## 实现相位补记（回溯重做 · protocolUnlinked S3 与 walker 文案轮）

- **① `protocolUnlinked` S1 / S2 / S3 分指（C3 / C6）**：
  - `crates/core/archi/src/api/extract/mod.rs`：`ProtocolSet` 增 S3 事实位 `constructor_claimed: bool`（TS 类值侧认领，与 S2 `witnessed` 分槽）。
  - `crates/core/archi/src/api/extract/ts.rs::extract_protocol`：非 `declare` 的导出变量声明且正文含 `typeof` / `apiGen` / `class`（`export const X: typeof apiGen.X = class { … }`）⇒ `constructor_claimed = true`；`satisfies typeof apiGen.x` 仍只置 S2 `witnessed`；有体实现声明仍不进声明集。
  - `crates/core/archi/src/api/mod.rs`：`entry_witnessed` 换 `entry_claims(root, element) -> (bool, bool)`（TS 实现入口一次读盘，S2 = `satisfies` + `typeof` + `apiGen`；S3 = `typeof` + `apiGen` + `class`），`load_contracts` 分别补位 `witnessed` / `constructor_claimed`。
  - `crates/core/archi/src/api/check.rs::unlinked`：三链接齐判——S3 仅在 `Language::TypeScript` 且协议声明集含 class（`Type` + `SymbolFace::Both`，`protocol_has_class` 单点）时要求；逐元素仍至多一条，缺失链接逐条收集后合并成一条文案（单缺时沿用原 S1 / S2 句与 S3 新句，多条时逐条点名）；S3 文案点 `S3 constructor` 与期望落点（实现入口）。
- **② `walker.rs` 协议格式整理口径（C6 / D-1）**：`step_api_generate` 成功 detail 的「生成物：写入 N 份 / 未变 M 份」与「生成物：零产出（契约面留白或入口未解析）」换「协议格式整理：…」（零产出句同批换「协议留白」）；`run/walker_test.rs` 六处文案断言（两处用例 doc + 四处 expected_detail）随动。
- **同批随动（既有断言 / 夹具）**：
  - `crates/core/archi/src/api/check_test.rs::protocolUnlinked三链接分层`：增 S3（TS 类协议缺构造面认领 ⇒ 一条，文案点 `S3` / `constructor` / 实现入口）与「S1 + S2 同缺 ⇒ 仍只一条且两条链接都点名」两段。
  - `crates/core/archi/src/api/extract/ts_test.rs::extract_protocol只读declare声明面与见证`：源加 `export const Widget: typeof apiGen.Widget = class {};`，断言 `constructor_claimed`（S2 与 S3 分槽）。
  - `crates/core/archi/src/api/mod_test.rs`：新增 `load_contracts_ts入口构造面认领`（TS 入口 `export const Store: typeof apiGen.Store = class { … }` ⇒ `constructor_claimed` 在案且不置 S2 `witnessed`）。
  - `crates/core/archi/tests/corpus/drift/api-protocol-map/repo/src/mod/mod.ts`：类实现换值侧认领 `export const Widget: typeof apiGen.Widget = class { … }`——保持该语料「零判据 / `status = clean`」原意与金样逐字不变（`api-internal-def` 的 S2 单缺句逐字未变，金样不动）。
- **未执行**：`cargo check` / `cargo clippy` / `cargo test` / `pnpm check` / `archi_check`（agent 内不跑静态门禁与测试，交桌面端执行）。

## 16 · 回溯重做（dev-design 裁定落地 · D-10 … D-14）

> 依据 `design.md` **D-10**（冻结数据面处置）/ **D-11**（空 `path` 的装载期与漂移判据语义）/ **D-12**（AC-2 `protocol_addresses` 单点接线）/ **D-13**（AC-10 不得复述 `format.rs` 头注释）/ **D-14**（`verify_protocol` 顶层自由 fn 命名闸）与 **Q-7 / Q-8**。**次序即依赖**：登记定稿与协议对齐（D-10）→ 装载期语义（D-11）→ 收录集单点接线（D-12）→ 知识去复述（D-13）→ 命名闸收紧（D-14）→ 门禁复读与收口。既有断言 / 夹具的随动写在所属源码任务内；新增用例细目归测试相位。

- [x] **D-10 ① 登记定稿（本相位已以 `archi_relation` 落盘）**：`Backend.Infra.AgentRuntime → Backend.Core.Archi` 的 `apis` 删已退役名 `ApiStatus` → `["ApiFindingSeverity", "ElementKind", "FixTarget", "SearchScope", "WriteAction"]`；`types` 四项 / `desc` / 方向逐字不动；`03-backend-infra.toml` diff 恰一行
- [x] **D-10 ② 未接线协议两行对齐**：`packages/desktop/src-tauri/src/lib.i.rs` 第 350 行 `pub type ArchiApiGenerate = fn(&str) -> Result<serde_json::Value, String>;` → `pub type ArchiApiFormat = fn(&str) -> Result<serde_json::Value, String>;`；第 426 行 `const _: ArchiApiGenerate = super::archi_api_generate;` → `const _: ArchiApiFormat = super::archi_api_format;`；其余逐字不动（未接线、不进编译）；其余 22 份 `.i.rs` 逐字不动（D25 经 D-10 修订）
- [x] **D-11 装载期 I4 前置**（`crates/core/archi/src/graph.rs::outside_path`）：`entry` / `api` 两支各加 `if !element.path.is_empty()` 前置（`path` 空时无覆盖范围可越 ⇒ 不产 `OutsidePath`）；`path` 自身越界（空串条 / 非同根）判据与 `message` 模板不变
- [x] **D-11 既有断言随动**（`crates/core/archi/src/graph_test.rs`）：`入口越界跳过无入口与非法形态三类` 的「空 `path` + `entry`」段改判零 `OutsidePath`（装载放行）；补「空 `path` + 显式 `api`」同判零 `OutsidePath`；三字段越界 / 三对象重复 / `outsidePath` 线词用例照旧
- [x] **D-11 死判据测试重录**（`crates/core/archi/src/drift/mod_test.rs`）：`apiWithoutPath换锚协议地址` 由「装载期停摆（`outsidePath`）∧ 零 `apiWithoutPath`」重录为**可达**断言——`path` 空 ∧ 有协议地址 ⇒ `report.model.structural_errors` 空、`model.elements` 含该元素、`model.warnings` 含恰一条 `kind = ApiWithoutPath`（composite 例为唯一一条；module / package 例与 `noPath` 并列）——`occurrences` 一条 = 协议地址 + `line = 0`，`message` 点名「协议不在判据射程」与「从未被读取」，零 `api_findings`、`passed = true` / `status = warnings`；「无协议地址（`api = "none"` / `entry = "none"`）零 `apiWithoutPath`」同批随测（细目交测试相位）（本轮落盘：断言 `structural_errors` 空、`model.elements = 2`、`apiWithoutPath` 恰一条（occurrence = `src/core/lib.i.rs` + `line = 0`）、与 `noPath` 并列、零 `apiFindings`、`passed = true`；`status` 一条按 `desktop-archi-drift` 要求的「MUST NOT 影响 `passed` 与 `status`（推导序不变）」断言 `!= errors`——`model.warnings` 不入 `derive_status` 入参，与 `noPath` 同档；spec 同节 Scenario「不进 passed 与判据面」尾句写 `status = warnings` 与本句冲突，以「推导序不变」句与代码事实为准，交归档前口径统一）
- [x] **D-12 收录集纯核心**（`crates/core/archi/src/api/format.rs`）：抽出 `pub(crate) fn addresses_of(root: &Path, elements: &[ArchiElement]) -> Vec<ProtocolAddress>`（现 `protocol_addresses` 的循环体；跳过 `path` 空 / `api_rel` 为 `None` / `stem_of` 为 `None`；排序去重不变）；`pub fn protocol_addresses(root)` 保持签名与行为（`elements_of(root)?` + `addresses_of`；坏模型仍 `ApiError::Element`）
- [x] **D-12 单点接线**（`crates/core/archi/src/api/mod.rs::load_contracts`）：协议装载清单改由 `format::addresses_of(root, elements)` 的 `fqn → ProtocolAddress` 表驱动（`symbols` / `wired` / `doc_present` 的逐元素计算面不变，仍在 `path` 非空元素上全量产出；只有协议文件的读取与 `protocols` / `protocol_rel` 两表受该表约束：表内且 `path.is_file()` 才读；`load_contracts` 内不再调 `paths::api_rel`；`elements.is_empty()` ⇒ 表空 ⇒ 零装载——`drift::check` 结构错停摆仍出报告的路径不变）；两闸（`check::{foreign_deps, undeclared_deps}`）读 `input.protocols` 即收录集 ∩ 在盘（源码内零第二份「遍历求地址」）
- [x] **D-12 既有断言随动**（`crates/core/archi/src/api/mod_test.rs`）：`load_contracts` 合成 elements 夹具照常（`addresses_of` 纯函数零读模型）；补「地址在收录集而文件不在盘 ⇒ 不进 `protocols` / `protocol_rel`」；`protocol_addresses` 既有断言（显式 / 派生 / 跳过 / 坏模型 Err）逐字不变
- [x] **D-13 知识去复述**（`crates/infra/agent/src/archi-knowledge.md`「协议写法」节）：删实现侧须知句——接线安装句（`#[path = "<入口主干>.i.rs"] pub mod api_gen;` / `import type * as apiGen from './<入口主干>.i';` 的写法句）、见证转发句与编译器错误号（`super::…` / `E0053` / `E0308`）、lint 陷阱（`const _: T = x` 撞 `TS6133`）、跨元素纪律句（`MUST NOT use 实现文件` / `MUST NOT import 实现文件` / `relation 的 apis ∪ types` 列名）；保留作者须知（`pub trait Ops` 的 op 判据 / RPITIT async 写法 / `impl Ops for ()` / `#[path] mod api_gen` / `satisfies typeof apiGen.<名>` / `public` / `Promise<T>` 的命名与语义 / 命名规则 / T1–T9 / 格式一句）+ 一句指路（「实现侧接线 / 见证 / 跨元素纪律见协议文件头注释，`archi_contract(action = "format")` 刷」）
- [x] **D-13 知识测试随动**（`crates/infra/agent/src/archi_knowledge_test.rs`）：禁针零命中（`E0053` / `E0308` / `TS6133` / `TS6192` / `TS6196` / `super::…` 转发句 / `MUST NOT use 实现文件` / `MUST NOT import 实现文件` / `relation 的 apis` 列名句 / 接线安装句 / `const _: T = x`）；AC-10 点名约定名逐名在场（`pub trait Ops` / `impl Ops for ()` / `#[path]` / `export declare` / `Promise<T>` / `public` / `satisfies` / T1–T9）；**体量四数（两处精确 `assert_eq!` + 两门限文案）按删句后的实测再次重冻**（MUST NOT 抬锚）（本轮重冻：骨架 7974 B / 全文 8194 B；门限 7976 / 8196 未抬，余量 2 B / 2 B，四数已按删句后实测再冻）
- [x] **D-14 命名闸收紧**（`crates/core/archi/src/api/naming.rs::verify_rust`）：任何顶层 `syn::Item::Fn`（无论有无函数体 / 是否 `pub` / 是否已有 `pub trait Ops`）一律 `ApiError::Contract`（`message` 点名行号 + 名字 + 出路「协议文件只声明不实现：op 写进 `pub trait Ops`；见证写 `impl Ops for ()`」）；删 `has_ops_trait` 作为自由 fn 放行条件；顶层无体 `fn f();` 由既有 parser 判 `ApiError::Syntax`；`impl Ops for ()` 的带体方法（`ImplItem`）不误报；其余判据不变
- [x] **D-14 既有断言随动**（`crates/core/archi/src/api/mod_test.rs`）：`verify_protocolrust负向归contract与syntax` 增两例——有 `pub trait Ops` + 顶层自由 fn 带体 ⇒ `Contract`；顶层 `fn f();` ⇒ `Syntax`；既有负向五例与两语言正向用例不回归
- [x] **门禁复读与收口**：`archi_check` 全仓复读 ⇒ `status = warnings` / `passed = true` / `errors` / `apiErrors` / `structuralErrors` 空；`apiRelationMismatch`（`AgentRuntime→Core.Archi`）与 `apiUnfulfilled`（Shell 的 `archi_api_generate`）零命中；`modelWarnings` 无 `apiWithoutPath`（本仓 6 个空 `path` composite 无协议地址）；`protocolUnlinked` 23 条（未接线）与 `artifacts.unformatted` 非空（Q-5）保持预期；`git status --porcelain` 逐行销账（`.dev-team/architecture/graph/model/03-backend-infra.toml` 一行 + `src/lib.i.rs` 两行 + 本阶段各文件）（本轮实测：`archi_check` 返回的仍是旧二进制报告 `status = warnings` / `passed = true` / `errors` 空，词表还是 `schemaMissing` + 旧 `apiMissing`、`modelWarnings` 6 条旧口径 `apiWithoutPath`——成因同「实现相位补记 · 架构漂移门禁」已记的旧二进制；`artifacts.mismatched = ["packages/desktop/src-tauri/src/lib.i.rs"]` 正是 D-10 ② 两行所致；非 change 目录改动 = `packages/desktop/package.json`（版本 patch）、`crates/**` 与 `packages/desktop/src/**` 本清单文件、数据面两条最小例外（`config.json` 一条 ignore / `03-backend-infra.toml` 一行））
- [x] **Q-7 / Q-8 归档前补记**：`desktop-archi-model` delta 的 I4 行 / 扩面段补「`path` 非空」前置句（D-11）；AC-11 括注按 D-10 改写（模型一名 + `src/lib.i.rs` 两行两条最小例外）；两项均不改变验收语义

## 登记补正（回溯重做 · 设计自纠轮）

> 本轮回溯均属 dev-design 自身产物（登记类缺陷）：只补 `design.md` 变更清单与 `tasks.md` 任务条目，不动任何源码 / 数据面（下述文件的上轮落盘已在「实现相位补记」记明）。

- [x] **① 变更清单补齐（design.md，与「实现相位补记」逐项对齐）**：`Backend.Infra.AgentRuntime` 补入 `crates/infra/agent/src/{compose.rs,compose_test.rs,lib.rs,sdk/runner.rs,sdk/protect/reason.rs,sdk/protect/reason_test.rs}` 六行（锁面 doc / 政策句 / 写盘端口 doc 文案随动，零形状零行为）；`Backend.Shell` 补入 `packages/desktop/src-tauri/src/commands/{change_flow,exec,env}/mod.rs` 三行（doc / 行注释随动）与 `packages/desktop/src-tauri/src/lib_test.rs` 一行（登记面守卫 + 新增 `all_commands!` 断言，用例内容归测试相位）；`Desktop.Views.Architecture` 补入 `packages/desktop/src/views/architecture/lib/surface-usage.ts` 一行（doc 换协议口径）；`Backend.Core.Orchestration.Port` 补入 `crates/core/orchestration/src/port_test.rs` 一行（段界锚 `契约生成缝` → `协议格式整理缝`）
- [x] **② 行为改动落成实现任务**：`crates/core/archi/src/resolve.rs`（+ `resolve_test.rs`：三资产面换协议面——`ResolveGaps.protocols` / `ResolveAssets.protocol` / `ResolveAssetFiles.protocol` / `element_facts` 的 `protocol` 缺口）、`search.rs`（+ `search_test.rs`：doc 检索第二条固定规则换在盘协议文件 `api_rel`）、`relation.rs`（`facts_at` 删契约投影分支，`drift::edge_used_for(&edges)` 直判）补为阶段 5 的正式 `- [x]` 任务（原仅「设计定稿补登」一句）；`drift::edge_used_for` 去 `contract` 入参并入阶段 6 的 `drift/mod.rs` 任务
- [x] **③ Q-2 对齐**：`design.md` 的 Q-2 / 对齐说明 / `### 禁止修改文件` 与「实现相位补记（回溯重做）」的「Q-2 裁决例外（用户批准的最小夹具例外）」同批改记「已批」（只改夹具、不改断言；`packages/desktop/src/views/changes/change-detail-view.test.tsx` 仍**不入变更清单**，只在 `### 禁止修改文件` 与 Q-2 登记）

## 实现相位补记（回溯重做 · D-10 … D-14 落地轮）

- **落盘清单（本轮改动）**：
  - `packages/desktop/src-tauri/src/lib.i.rs`：两行 op 名对齐（`ArchiApiGenerate` → `ArchiApiFormat` / `super::archi_api_generate` → `super::archi_api_format`），其余逐字不动（D-10 ②）。
  - `crates/core/archi/src/graph.rs`：`outside_path()` 的 `entry` / `api` 两支以 `path` 非空为前置（`path` 空直接 `continue`），`path` 自身越界判据与 `message` 模板不变（D-11）；`api/paths.rs` 的 I4 说明句同批改口。
  - `crates/core/archi/src/api/format.rs`：新增 `pub(crate) fn addresses_of(root, elements)`（`protocol_addresses` 的循环体），`protocol_addresses(root)` = `elements_of(root)?` + `addresses_of`（签名与行为不变）（D-12）。
  - `crates/core/archi/src/api/mod.rs`：`load_contracts` 的协议装载清单改由 `format::addresses_of` 的 `fqn → ProtocolAddress` 表驱动（表内且 `is_file()` 才读；`protocols` / `protocol_rel` 只来自该表；`load_contracts` 内不再调 `paths::api_rel`；`symbols` / `wired` / `doc_present` 计算面不变）（D-12）。
  - `crates/core/archi/src/api/naming.rs`：`verify_rust` 对任何顶层 `syn::Item::Fn` 一律 `ApiError::Contract`（删 `has_ops_trait` 放行条件与自由 fn 累积位），顶层无体 `fn f();` 由 parser 先判 `ApiError::Syntax`（D-14）；模块头四判据 ② 同批改口。
  - `crates/infra/agent/src/archi-knowledge.md`：「协议写法」节删实现侧须知句（接线安装句、见证转发句与 `E0053` / `E0308`、`const _: T = x` 撞 `TS6133`、跨元素纪律句与 `relation 的 apis ∪ types` 列名句），保留作者须知（`pub trait Ops` / RPITIT / `impl Ops for ()` / `#[path] mod api_gen` / `satisfies typeof apiGen.<名>` / `public` / `Promise<T>` / 命名规则 / 踩坑 T1–T9 / 格式句）+ 一句指路（D-13）。
  - 同批既有断言随动：`graph_test.rs`（空 `path` + `entry` / 显式 `api` 改判零 `OutsidePath`）、`drift/mod_test.rs`（`apiWithoutPath换锚协议地址` 重录为可达断言 + 新 `apiWithoutPath与noPath分档且无地址零条`）、`api/mod_test.rs`（`verify_protocolrust负向归contract与syntax` 增「有 `pub trait Ops` + 顶层自由 fn ⇒ `Contract`」「顶层 `fn f();` ⇒ `Syntax`」两例；`load_contracts跳过无协议地址与缺盘元素` 增 `addresses_of` 表驱动断言）、`archi_knowledge_test.rs`（禁针 + 约定名 + T1–T9 断言；体量四数重冻）。
  - 归档前文本补记（Q-7 / Q-8）：`specs/desktop-archi-model/spec.md` 的 I4 行 / 扩面段 / 分级尺子句补「`path` 非空」前置；`proposal.md` 的 AC-11 括注按 D-10 改记两条最小例外。
- **体量重冻（D-13）**：删句 + 新增踩坑 bullet 后实测骨架 7974 B / 全文 8194 B（派生段恒 220 B）；门限 7976 B / 8196 B **未抬**（余量收窄到 2 B / 2 B），仅两处精确 `assert_eq!` 与失败文案按实测重录。
- **口径冲突（交归档前统一，不阻断）**：`specs/desktop-archi-drift/spec.md` 的 `apiWithoutPath` 要求句写「MUST NOT 影响 `passed` 与 `status`（`passed` 三合取形状逐字不变）」且「`status` 推导序不变」，而同一 requirement 的 Scenario「不进 passed 与判据面」尾句写 `status = warnings`。实现按前者（`model.warnings` 不入 `derive_status` 入参，与 `noPath` 同档：`api-class-ref` 等金样就是「有 `noPath` 仍 `clean`」），测试断言 `passed = true` / `status != errors`。
- **未执行（交桌面端）**：`cargo check` / `cargo clippy` / `cargo test` / `pnpm check` / `pnpm run bindings:export`（agent 内不跑静态门禁与测试）；本仓 `archi_check` 读数仍来自变更前构建的桌面端二进制（`schemaMissing` 词表 + 旧 `apiWithoutPath` 消息，同前几轮已记成因），新词表读数待用本变更编译出的二进制重跑。

## 实现相位补记（回溯重做 · 旧规则合规轮）

> **用户裁决**：本仓当前桌面端跑的是**旧生成器**（读 `.schema.json` 产 `.i.rs`）——「想改 `lib.i.rs` 就重写 `.schema.json`；schema 覆盖不了的规则可录豁免」。据此回退 A 形态协议面，改按**旧规则生成物形态**合规：`lib.i.rs` = 旧规则生成物形态（`pub type <F> = fn(…)` + `const _: <F> = super::<name>;` 见证 + `$defs` 类型副本），schema 与协议同步重写；`cargo check --workspace --all-targets` / `cargo test --workspace` / `cargo clippy -p archi --all-targets` 已实跑通过。

- **① `crates/core/archi/src/lib.i.rs`（旧规则生成物形态）**：`ArchiApiFindingKind` 换 12 值（`apiMissing` 换面、增 `protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked`、`apiUnfulfilled` 承接旧「有约定无兑现」）；`FixScope::Schema` → `FixScope::Api`；`ResolveGaps` / `ResolveAssets` / `ResolveAssetFiles` 换协议面（`protocols` / `protocol`）；`ArchiApiRef` 两字段（`contractPath` / `apiPath`）；`ArchiApiCheck` 三键（`meta` / `unformatted` / `orphaned`）；`ArchiInterfaceAsset` 删 `categories`；`ArchiDiagnosticKind.entryOutsidePath` → `outsidePath`；`ApiStatus` 移除（`api: Option<String>` 三态）；`ApiSymbol` / `ApiParam` / `ArchiReexportAlias` 补 `Eq`、`ApiSymbol.throw` 文档换协议口径；删除退役类型（`ApiStatus` / `BootstrapDrafts` / `CommonRule` / `ArtifactDiff` / `Contract` / `ContractOp` / `EmitTarget` / `OpReexport` / `ApiSnapshot` / `ApiCheckInput` / `ApiMeta`）与 `is_identifier` 别名 / 见证。
- **② schema 重写（用户裁决例外，破 D-26「不写 `.schema.json`」；「不删」仍守）**：`Backend/Core/Archi.schema.json` 与①同名条目同步（12 值枚举 / `FixScope.Api` / Resolve 三型的 protocol 字段 / 两字段 `ArchiApiRef` / 三键 `ArchiApiCheck` / 去 `categories` / `outsidePath` / 删 `$defs.ApiStatus` 与上述退役类型 / 删 `properties.ApiStatus` 与 `properties.is_identifier` / 三个 `api` 字段换三态）；`Backend/Shell.schema.json` 的 `archi_api_generate` 改名 `archi_api_format`（`archi_api_check` 描述换 unformatted / orphaned 口径）。其余 33 份 `.schema.json` 零改动。
- **③ 既有断言随动（改判旧形态 / 新 schema 现状）**：`crates/core/archi/src/lib_test.rs`（`lib协议文件重写为a形态且退役符号零命中` 改判旧形态别名 + 见证；`契约同源reexport五处与apiRefMissing描述句` 删 `OpReexport` / `Contract` / `ContractOp` 三块 schema 断言）、`crates/core/archi/src/drift/config_test.rs::两型形状与契约生成锚`（`load_config` 断言换 `pub type LoadConfig` + `const _: LoadConfig`）、`crates/infra/archi/src/lib_test.rs`（两条 A 形态断言改判旧形态）、`crates/infra/agent/src/archi_knowledge_test.rs`（`archi_contract` 句数界 `2..=3` → `2..=4`：知识文本另有协议写法段两处命中）。
- **④ 实现修补**：`crates/core/archi/src/api/naming.rs::verify_rust`——`syn::Item::Verbatim` 顶层无体 `fn f();` 归 `ApiError::Syntax`（`syn` 2 把 `fn f();` 解成 `Item::Verbatim` 而非解析错，原实现落到 `_ => {}` 放行）；`crates/infra/archi/src/lib.rs` 删两处重复 `impl … { new }`（构造器仍由 `lib.i.rs` 生成物提供）。
- **本轮验证（agent 内已跑）**：`cargo check --workspace --all-targets` 通过；`cargo test --workspace` 全绿（archi 1416 + vocabulary 19 + golden 18 + archi-runtime 50 + agent-runtime 1415 + 其余各 crate）；`cargo clippy -p archi --all-targets` 零告警；旧二进制 `archi_check`：`status = warnings` / `passed = true` / `errors` / `apiErrors` / `structuralErrors` 空，`apiMissing` 归零（Shell 改名后），`apiUndeclared 4`（新协议面类型，warn），`artifacts.mismatched` 只剩 `crates/core/archi/src/lib.i.rs`。
- **与 AC 的口径差（用户裁决，待归档前统一）**：AC-1 的 A 形态（`pub trait Ops` / `impl Ops for ()`）本仓当前不成立（协议面 = 旧规则生成物形态）；AC-11 / D-26 的「35 份 `.schema.json` 不写」被②两份重写打破（`不删` 仍守）。

## 实现相位补记（回溯重做 · AC-9 提示词闭环轮）

- **① 三份 planner 登记字段补 `api` 三态 + `api = "none"` 留白句**：`proposal-planner.md` / `dev-design-planner.md` / `code-analyze-planner.md` 的登记字段清单均换 `path` / `entry` / `api` 三态 / `relation.apis` / `relation.types`；三份均写入 `api = "none"` 留白句（proposal 禁令句 + 三面表 `api` 行点 `pub trait Ops` / `export declare` 归下游；dev-design / code-analyze 的接口面纪律句换 `api = "none"` + 空协议，并补 `api` 省略时地址由 `entry` 派生句）。
- **② dev-design / code-analyze 补写闸面**（`desktop-phase-prompts` spec:77 ④ / Module Contract「写闸面」）：两份均加「写闸与判据：写闸只查语法 + 命名（单文件、零模型），跨元素判据由 `archi_check` 轮末报」。
- **③ 清除 4 份 prompt 的退役生成物指代**：`implementation-generator.md`「生成物三类差异」→「协议格式差异」；`proposal-planner.md` 禁令句「生成物的渲染输入是协议文件」→「`format` 的对象是协议文件」；`dev-design-planner.md` 与 `code-analyze-planner.md` 的架构写面去掉「+ 生成物」（三件：登记定稿 + 协议文件 + 模块文档）；`code-analyze-planner.md` 的 Role 与约束句「协议文件 / 资产与生成物」去掉生成物。
- **④ `test-design-evaluator.md` T11 退役值 `declared` 换现行三态示例**：换为「`api` 省略 → 显式协议路径，`api = "none"` 为留白态」。
- **⑤ 同批随动 `write/phase_table_test.rs`**：`三份写权planner零形态长表与零路径模板` 去掉 `api = "` 的整串禁令（改为按 `api = "none"` 留白句计数对齐）并补 `api = "none"` 在场、`api` 三态在场、`生成物` 零命中三条断言；`登记定稿 + 协议文件 + 模块文档 + 生成物` 三处 needle 改三件；`改完代码自查未声明依赖与生成物三类差异` 三处 needle（自检句 / 契约纪律句 / 三条纪律保留）改「协议格式差异」；T11 needle 换新三态示例；实现生成器「生成物」零命中断言放宽到整串 `生成物`。
- **不改拓扑与数据面**：零模型 / `.schema.json` / `.i.*` / `.dev-team` 改动。
- **未执行（交桌面端）**：`cargo test` / `cargo clippy` / `pnpm check`（agent 内不跑静态门禁与测试）。
