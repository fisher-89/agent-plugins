# 测试设计: archi-rust-type-alias-extraction

> **输入**：本目录 `proposal.md`（AC-1–AC-10 + 决策表 + 涉及模块 / 禁止修改模块 + 风险）、`design.md`（C1–C10 / DD1–DD16 / Q1–Q9 / 变更清单 / 数据模型 / crate 内面改动表）、`specs/desktop-archi-api/spec.md`（MODIFIED ×4 + ADDED ×2 + Module Contract）与 `specs/desktop-archi-api-check/spec.md`（ADDED ×1 + Module Contract）、`tasks.md`（实现次序与红期口径）。**无上版本 `test-design.md`**（本目录此前无该文件）。
> **范围**：只设计单元测试范围、测试面与断言口径；不写测试命令细节（`cargo fmt` / `clippy` / `nextest` / `git status` / `archi_check` 复跑等机械步骤由桌面端静态检查与执行门禁承接，本文不复制命令串）。
> **测试框架与测区（实测）**：后端 Rust 2021 workspace（`packages/desktop/src-tauri`，crate `crates/core/archi`，零 dev-dependency），运行器 `cargo test -p archi`（语料金样另 `cargo test -p archi --test golden_test`）；零外部断言库——断言一律 `assert!` / `assert_eq!` 带中文失败消息。crate 内测试是同目录 sidecar `<源文件主干>_test.rs`，经源模块尾部 `#[cfg(test)] mod <名>_test;` 挂载（`api/mod.rs` / `api/extract/mod.rs` / `api/emit/mod.rs` 三处既有挂载面）；crate 根**模块级**测试落在 `src/lib_test.rs`（文件头即「crate 根模块级测试（`Backend.Core.Archi`）」）。真实临时工作区由 `std::env::temp_dir()` + RAII `TempDir` 在测试内自建；中文测试函数名由 `#![cfg_attr(test, allow(non_snake_case))]` 放行；源码形态（单点 / 计数 / 零命中）的既有判据手法是 `include_str!` 自证（`api/extract/rust_test.rs` / `api/mod_test.rs` / `api/emit/{rust,ts}_test.rs` / `lib_test.rs` 先例，形态类断言一律先剔注释行再计数）；语料金样在 `tests/corpus/emit/**`（10 份 `.golden`，`DESKTOP_GOLDEN_REWRITE=1` 显式重录、人工确认 diff）。**本变更零前端射程**（`ApiType` / `ApiSymbol` 是进程内类型不进 DTO ⇒ 零 `vp test` 面、`bindings:export` 零 diff）。
> **契约资产核对（`design.md` 变更清单三类，全部在盘）**：① 模块文档 `.dev-team/architecture/models/Backend/Core/Archi.md` 在盘、全文已读、零受影响表述（`outcome` / `Outcome` / `ApiType` / `ApiSymbol` / `SymbolFace` / `common` / `pub type` 零命中 ⇒ 零改动）；② 接口定义 `.dev-team/architecture/models/Backend/Core/Archi.schema.json` 在盘且可解析（`properties` 54 键 = 9 op + 45 类型导出 `$ref`；`$defs` 166 项；`archi_detail` 的 `types` 166 = enum 34 + object 132），本变更 5 个同名 `$defs` 条目（`ApiType` / `ApiSymbol` / `ApiSymbolKind` / `SymbolFace` / `CommonRule`）已同批落盘、`lib.i.rs` 经 `archi_contract(generate)` 已重生成；③ 模型声明 `.dev-team/architecture/graph/model/*.toml` 在盘、逐字不动（零 `archi_element` / `archi_relation`）。⇒ `## 不可测试项` 无「契约资产未落盘」项。
> **入口与一致性核对（`archi_detail Backend.Core.Archi` 实测）**：`kind = package`、`path = ["./packages/desktop/src-tauri/crates/core/archi/"]`、`entry = packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`）、`api = declared` ⇒ **入口已声明**。有效契约（9 op / 166 具名类型）与 `design.md` **双向核对通过**：`公共函数 / API` 表零增量（9 个 op 逐字不变）↔ `properties` 的 9 个 `x-function` 键同名同项；`类型定义` 表 5 行逐项在 `$defs` 找到（`ApiType.oneOf` 恰 10 支、无 `Outcome`；`ApiSymbol.properties.throw == {"anyOf":[{"$ref":"#/$defs/ApiType"},{"type":"null"}]}` 且进 `required`（11 项）；`ApiSymbolKind` / `SymbolFace` / `CommonRule` description 同文；`ApiSymbol.returns` / `throw` description 同文）↔ 接口定义本次新增 / 修改条目全部在设计有说明。⇒ **一致性核对通过**；`design.md` 自述计数（`properties` 45 键 = 9 op + 36 类型导出、`$defs` 157 项）与在盘读数（54 键 = 9 op + 45 类型导出、166 项）相差 9 的措辞差异登记在 `## 不可测试项 1`（条目面无不一致）。**生成物不作取数面**：`lib.i.rs` 只作为 AC-8 契约同源测试的断言对象，测试面一律取接口定义与 `design.md` 的 crate 内面改动表。
> **一致性核对后的测试面口径**：契约面（9 op + 166 具名类型）全量映射为 `#### 待测功能` 条目并各至少一行用例（既有项为回归锚、本次 5 个改动类型另有修改行）；行为 / 场景 / 异常 / 边界取 `design.md`（C1–C10 / DD1–DD16 / 数据模型 / crate 内面改动表）与两份 spec delta 的 `#### Scenario:`，**MUST NOT 只从接口定义复述**；`design.md` 的 crate 内面改动（`walk_items` / `push_type` / `quote_like` / `schema_draft` / `entry_type` / `validate_schema` / `verify_defs` / `emit::*::render` 等）同样映射为待测功能条目与用例行。
> **粒度判定（两个正交判据：入口定单元 / 契约面与设计面定测什么）**：

| `design.md` 分组 | 入口读数 | 契约面 / 设计面 | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Core.Archi`（`kind = package`、`修改意图 = 修改行为`） | `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（`resolvedEntry.path` 有值、`problem = null`） | 有效契约 `Archi.schema.json`（9 op / 166 具名类型；5 个类型条目本次修改）；与 `design.md` 一致性核对通过 ⇒ 测试面取接口面 + `design.md` 的 crate 内面改动（C1–C10 / DD1–DD16）+ spec delta 场景 | **模块级**（恰一个章节） | 入口同级 + crate 内既有 sidecar / 集成测试（见章节标题） |
| `### 无归属`：`packages/desktop/package.json` / `Archi.schema.json` / `Archi.md` / `graph/model/*.toml` / `openspec/**` | — | 无（版本行 / 契约资产 / 模型声明 / 变更文稿） | 无测试单元（见 `## 不可测试项 5`） | — |
| 旁观 9 组：`Backend.Shell` / `Backend.Core.Checks` / `Backend.Core.Workflow` / `Backend.Infra.AgentRuntime` / `Backend.Infra.Exec` / `Backend.Infra.VcsRuntime` / `Backend.Infra.Watch` / `Backend.Core.Orchestration.Port` / `Backend.Core.Orchestration.State` | 各自入口已声明（`design.md`「涉及模块对齐」表）但**本批零文件改动** | 无代码 / 契约改动（红期数据待迁 / 判据读数） | 无测试变更（既有测试原样复跑；读数归 `## 不可测试项 3 / 4`） | — |

> **测试面与落点的唯一表达**：`Backend.Core.Archi` 入口已声明 ⇒ 本模块**恰一个**模块级章节；章节标题右侧列出本次涉及的全部测试文件（9 份改 / 增（含 `tests/golden_test.rs`）+ 7 份既有回归载体，均为 crate 内既有文件，无新增测试文件）。`api/extract/rust.rs` / `api/extract/mod.rs` / `api/extract/ts.rs` / `api/mod.rs` / `api/schema.rs` / `api/emit/{rust,ts}.rs` / `api/common.json` / `lib.i.rs` / `tests/corpus/emit/**` 都是模块内文件，各自**不另立文件级章节**；其行为由模块级用例经入口与 crate 内公开面（`extract_file` / `extract_crate` / `normalize_signature` / `signature_of` / `schema_type` / `validate_schema` / `verify_defs` / `bootstrap` / `render`）间接覆盖，逐条登记在 `## 间接覆盖`。未列出的既有测试文件（`dto_test.rs` / `graph_test.rs` / `model_test.rs` / `edit/*_test.rs` / `parse/*_test.rs` / `scan/*_test.rs` / `search_test.rs` / `tree_test.rs` / `api/render_test.rs` / `api/diff_test.rs` / `api/emit/mod_test.rs` / `api/contract_test.rs` 之外的 crate 面 / `tests/perf.rs` / `tests/vocabulary_test.rs`）本批零改动、不承载本设计的新用例，既有断言随执行门禁原样复跑。
> **迭代类型词汇**：`新增`（本变更引入的断言面）/ `修改`（既有断言换面或夹具随动）/ `回归`（断言语义不变的对照 / 零改动反向锚）。红期接受项在条件列写明「红期接受」，迭代类型按 `修改` 登记。

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 10 条 AC（AC-1…AC-10）；每条都必须在此出现。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|-------|---------|----------------|
| AC-1 | **A 抽取**：顶层 `pub type X = u8;` → `kind = Type`、`face = Type`、`visibility = External`、`returns = ApiType::Int`、`line` 指声明行；`pub(crate) type` → `CrateOnly`、私有 → 不入集、`#[cfg(test)] mod` 内 → `TestOnly`；文件子模块 `pub mod inner;` 内 `pub type` → `External`（私有内联 mod 对照 `CrateOnly`；proposal 字面 `mod inner;` 的歧义见 `## 不可测试项 6`）；`pub use inner::Alias;`（Name 叶原地升级，符号恰 1 条）与 `pub use inner::Alias as B;`（Rename 叶克隆，两条在案）；`#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;` 中 `pub type IsIdentifier = fn(&str) -> bool;` 经 `mark_declared_pub` 后提升为 `External`；`push_type` 第 4 形参 `face` 四调用点各传、体内 kind→face 映射删除 | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust_test.rs` |
| AC-2 | **`quote_like` BareFn 与自证锚**：`fn(&str) -> bool` → `Unknown("fn(&str) -> bool")`；`fn()` → `Unknown("fn()")`；嵌套 `fn(&str) -> Option<u8>` → `Unknown("fn(&str) -> Option")`（深一层实参不求值，近似如实断言）；既有 `f_never(input: fn())` 用例仍过；源码自证：`file: file.to_owned(),` 恰 2 处、`fn walk_items(` / `fn function_symbol(` 各恰 1 处、四内部函数零 `pub fn` 升格、`Visibility::*` 合计恰 23、6 个退役词（含注释）零命中、`syn::parse_file` 恰 4 处、零 `regex` / `Regex` | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust_test.rs` |
| AC-3 | **B 草稿过滤**：临时元素入口 `#[path="lib.i.rs"] mod api_gen; pub use api_gen::*;` + `pub fn is_identifier() -> bool`、同级 `lib.i.rs` 写 `pub type IsIdentifier = fn() -> bool;` → 草稿无 `IsIdentifier` 且 `validate_schema(草稿)` 通过；同元素真类型 `pub struct Config;` 仍在 `$defs`；反例 `pub fn walk_run` + `pub struct WalkRun` → 草稿只留 op 且照样过写闸；过滤名单用 `naming::function_alias`（不手写 pascal）、不按 `.i.rs` / `Protocol` 后缀、不滤 `<C>Protocol` / `<C>Constructor`；`fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String` 字面恰 1 处 | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs` |
| AC-4 | **D2 草稿投影**：`entry_type` 逐项对齐（`u32` → `{"type":"integer"}`；`Vec<String>` → `{"type":"array","items":{"type":"string"}}`；`BTreeMap<String, u8>` → `{"type":"object","additionalProperties":{"type":"integer"}}`；`Vec<Mode>` → items `$ref`；元组 `NodeKey` → note「待剪枝：(String, u32, …)」；`Pin<Box<…>>` → note「类型别名 → Pin」；`Arc<…>` → note「类型别名 → Arc」）；识别条件 `kind == Type ∧ face == Type ∧ returns 非缺省`（`Unknown("")` / `Unknown("()")` 缺省回落原模板）；TS interface / type alias 不入投影；产出条目 ⊆ 条目层允许集，草稿过写闸；`extract::extract_element(` 调用点恰 2 处不动 | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs` |
| AC-5 | **T 形状与值位根**：模块 op / `$defs` 方法 / 静态方法写 `throw` 过写闸；`throw` 挂进值位根（`allOf` 等非法形态写进 `throw` 内 → `ApiError` 且 pointer 点名）；`x-constructor` 的 `x-function` 带 `throw` → `ApiError`（与 `returns` / `async: true` 同款）；`throw` 不是值位允许集里的键（写进参数 schema 等值位即表外键 `ApiError`） | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/contract_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs` |
| AC-6 | **T 渲染与草稿**：`.i.rs` 三处（`op_function_type` / `method_signature` / `function_pointer`）出 `Result<T, E>`（E 经 `value_type`）；`.i.ts` 两处（`return_text` / `function_type` 读 `throw`）出 `{ ok: T } \| { err: E }`；`T` 缺省 → Rust `Result<(), E>` / TS `{ ok: void } \| { err: E }`；两槽模板原生硬编码（源码零 `common.json` 展开）、`common_type` 保留空转（空表恒 `None`）；`draft_function` 见 `throw` 写 `"throw": <json_type(throw)>`（与 `"async": true` 同款）；`json_type` 删 `Outcome` 臂 | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs` |
| AC-7 | **T 模型与通道退役**：`ApiType` 删 `Outcome`（11 → 10）、`render` 的 `result<…>` 臂删除；`schema_type` 删 `outcome` 分支；`rust.rs convert_type` 删 `"Result"` 分支 ⇒ 非返回位 `Result<…>` 落 `Named("Result")`；返回位外层 `Result<A, B>` → `returns = convert_type(A)`、`throw = Some(convert_type(B))`；`ts.rs` `"Promise"` 分支直取 `generic_argument(reference, 0)`；`ApiSymbol` 加 `throw: Option<ApiType>`（契约 `$defs.ApiSymbol` 加 `throw` 进 `required`，全部 `ApiSymbol { … }` 字面量同批补字段）；`api/common.json` 置 `{}`、`protocol_value_keys()` 归零、`outcome` 键从此 `ApiError`；`normalize_signature` / `signature_of` 有 `throw` → `fn(params) -> result<T, E>` | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/api/extract/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/ts_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs` |
| AC-8 | **契约与文档同步**：`Backend.Core.Archi` 契约资产 `$defs.ApiType.oneOf` 删 `Outcome`、`$defs.ApiSymbol` 加 `throw`、`$defs.ApiSymbolKind` / `SymbolFace` / `CommonRule` 描述与源码 doc 同文；源码 doc：`api/extract/rust.rs` 抽取面段补 `pub type → 类型（face = Type）`、`api/extract/mod.rs` 的 `ApiSymbolKind::Type` / `SymbolFace` doc 增补；归档后主 spec 同步；`packages/desktop/package.json` `version` +1 patch（`tauri.conf.json` 跟随；`Cargo.toml` 不随动） | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs`（契约同源 / 源码 doc 同文 / `lib.i.rs`）；规格文本与版本行见 `## 不可测试项 5` |
| AC-9 | **语料与红期**：`cargo test -p archi` 的 `api::extract::rust_test` / `api::mod_test` / `api::check_test` / `api::emit::*_test` 绿（explore §7.4 列出的待改写测试逐条改写）；`tests/golden_test.rs` 语料金样随 `common.json` 摘要重录（`DESKTOP_GOLDEN_REWRITE=1` + 人工确认）；`schema_test` 的 `validate_schema存量语料零回归` 因 8 份 `outcome` schema 红——**红期接受**（Q8），不得以改数据 / 加 `ignore` 消红；合入后 `load_contracts` 停摆、`archi check` 门禁 error（`CheckError::Config`），直到迁移批完成 | `Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/ts_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs`；红期口径见 `## 不可测试项 2` |
| AC-10 | **读数与卫生**：`apiUndeclared` 新增恰 3 条（`Backend.Core.Orchestration.Port` 一条含 3 名、`Backend.Core.Orchestration.State` 的 `NodeKey`、`Backend.Infra.AgentRuntime` 的 `ResumeTranscript`），均 warn、不进 `passed`；`Backend.Core.Archi` 9 个 `<F>` 与 `Backend.Infra.ArchiRuntime` 的 `FileStem` 经豁免零新报、`apiMissing` 零变化；不补 schema `$defs`、不加 `config.json` `ignore`，实测计数写入 `reports/`；`archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors`，`artifacts` 三列保持空；模型声明文件逐字不动；生成物 MUST NOT 手改 | —（读数 / 文件面，见 `## 不可测试项 4`）；判据面零改动回归：`Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs` |

> **覆盖方式归处**（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）：
> - **AC-1 / AC-2** → `api/extract/rust_test.rs` 的 `extract_file的type别名抽取` / `type别名可见性四值` / `type别名重导出路径` / `glob提升` / `同源` / `barefn原文` / `return位Result拆分` / `Result边界` + 自证锚行（`rust侧走ast不截行且零正则` / `visibility值域三值` / `file形参保持私有与face形参` / `退役名零命中` / `源码doc抽取面口径`）。
> - **AC-3 / AC-4** → `api/mod_test.rs` 的 `bootstrap伴生名过滤_IsIdentifier` / `真类型不误伤与冲突丢类型保op` / `名单同源与不按后缀猜` / `RHS投影（标量/容器）` / `RHS投影（具名/元组/泛型壳）` / `缺省回落与TS不入投影` / `schema_draft类型条目分派识别条件` / `schema_draft签名与extract_element调用点锚`；契约侧 `Archi.schema.json` 无本次新 op / 新具名类型（`CommonRule` / `ApiSymbol` 类型行另计）。
> - **AC-5** → `api/schema_test.rs` 的 `verify_defs值位throw根三处点名` / `throw合法形态放行` / `throw不是值位允许键` / `构造器禁throw` / `值位七根与四个下行口` / `validate_schema的throw整链过闸`；`api/contract_test.rs` 的 `ContractOp签名透传throw`；`api/paths_test.rs` 的 `is_rust_keyword不含throw`。
> - **AC-6** → `api/emit/rust_test.rs` 的三处两槽 / 缺省兜底 / `common_type` 空转行 + `api/emit/ts_test.rs` 的两处 / 缺省 / `render值声明不套整签名包装` + `api/mod_test.rs` 的 `bootstrap草稿throw写出` / `draft_function的throw与json_type无Outcome`。
> - **AC-7** → `api/extract/mod_test.rs` 的 `normalize_signature全api_type十值` / `throw短形` / `signature_of的throw读取` / `schema_type的outcome分支退役` / `render短形十值全可辨` / `ApiType十变体与ApiSymbol字段面` + `api/extract/rust_test.rs` 的 `convert_type` 相关行 + `api/extract/ts_test.rs` 的 `Promise` 行 + `api/mod_test.rs` 的 `parse_common` / `资产键` / `meta` 三行 + `api/schema_test.rs` 的 `verify_defs值位映射键派生自规则表` / `validate_schema的outcome表外键`。
> - **AC-8** → `lib_test.rs` 的 `契约同源throw与ApiSymbol字段` / `源码doc与schema描述同文` / `crate根出口面零随动`；规格文本 / 版本行归 `## 不可测试项 5`。
> - **AC-9** → C9 清单的既有断言改写行（`extract/{rust,mod,ts}_test.rs`、`api/mod_test.rs`、`emit/{rust,ts}_test.rs`）+ `tests/golden_test.rs` 的 `语料emit金样摘要重录` + `api/schema_test.rs` 的 `validate_schema存量语料零回归`（红期接受，见 `## 不可测试项 2`）。
> - **AC-10** → 无单元测试单元（读数 / 文件面，见 `## 不可测试项 4`）；`api/check_test.rs` 的 `apiUndeclared判据面零改动` / `apiMissing与判据词汇零改动` 为判据面零改动回归锚。

---

## 单元测试

<!-- Rust 侧套件为 src-tauri 工作区根注册的 cargo 测试（*_test.rs 共置模块，#[test] / #[test] + Chinese fn names），
   跨模块组合用例挂靠链路入口模块：无跨模块组合用例（本变更全在 Backend.Core.Archi 元素内，crate 内公开面直接驱动；
   红期读数 / 文件面读数组归不可测试项，不设独立集成测试章节）。 -->

### Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/ts_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/contract_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs / packages/desktop/src-tauri/crates/core/archi/src/resolve_test.rs / packages/desktop/src-tauri/crates/core/archi/src/relation_test.rs / packages/desktop/src-tauri/crates/core/archi/src/trace_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/config_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`api/extract/rust.rs` / `api/extract/mod.rs` / `api/extract/ts.rs` / `api/mod.rs` / `api/schema.rs` / `api/common.json` / `api/emit/rust.rs` / `api/emit/ts.rs` / `lib.i.rs` 与 `tests/corpus/emit/**` 都是模块内文件，各自**不另立文件级章节**。本章标题即本次测试文件清单的唯一表达：入口同级 `lib_test.rs`（既有，改：契约同源 / doc 同文 / 根出口锚）+ 7 份改动 / 新增用例 sidecar（`api/extract/{rust,mod,ts}_test.rs`、`api/mod_test.rs`、`api/schema_test.rs`、`api/emit/{rust,ts}_test.rs`）+ 1 份既有集成测试 `tests/golden_test.rs`（语料金样摘要重录）+ 7 份既有回归载体（`api/contract_test.rs`、`api/paths_test.rs`、`api/check_test.rs`、`resolve_test.rs`、`relation_test.rs`、`trace_test.rs`、`drift/config_test.rs`）；全部为既有文件，**零新增测试文件**。

**测试面**：`Archi.schema.json` 在盘、可解析且非空（**9 op / 166 具名类型** = 175 条，与 `design.md` 双向核对通过）= **有效契约**；按过程 4b 取 `archi_detail` 返回的接口面：**9 个 op 与 166 个具名类型（34 enum + 132 object，无纯 `$ref` 条目）逐个映射为 `#### 待测功能` 条目（9 + 166 = 175 条）**，每条在 `#### 用例` 至少一行——既有项同样是待测功能条目（回归口径：其接口面描述所述行为，MUST NOT 当回归锚略过）；本次 5 个改动类型（`ApiType` / `ApiSymbol` / `ApiSymbolKind` / `SymbolFace` / `CommonRule`）另有修改行。`design.md` 的 crate 内面改动（C1–C10 / DD1–DD16：`walk_items` / `push_type` / `function_symbol_with` / `convert_type` / `quote_like` / `normalize_signature` / `signature_of` / `schema_type` / `validate_schema` / `verify_defs` / `emit::*::render` / `bootstrap` / `schema_draft` / `entry_type` / `draft_function` / `json_type` / `common.json`）全部映射为待测功能条目并各有用例行。**用例条件**取 `design.md`（C1 / C2 / C3、DD1–DD16、数据模型「契约词表」「取数器模型」、C9 既有断言随动清单、C8 注）与两份 spec delta 的 `#### Scenario:`；新增 / 修改条目的用例条件取设计现行设计（接口定义只作条目派生与接口面描述），MUST NOT 只从接口定义复述。AC-10 / AC-8 的读数与版本 / 规格文本面不设测试单元（见 `## 不可测试项`）。

**用例分配（本次测试文件清单与承载面）**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/api/extract/rust_test.rs`（改） | AC-1 / AC-2 / AC-7(RS 侧) 全部行为行 + C9 机械改写（`extract_file多行签名ast归一` / `extract_file的api_type映射表` / `extract_file无法归类类型留痕`）+ 源码自证锚行（`rust侧走ast不截行且零正则` / `rust侧visibility值域三值且零unused` / `file形参保持私有与face形参` / `退役名在rust_rs源码面零命中` / `rust侧源码doc抽取面口径` / `extract_crate管线次序与退役名零命中`） |
| `src/api/extract/mod_test.rs`（改） | `ApiType` 删 `Outcome`（10 变体）/ `render` 短形十值 / `normalize_signature` · `signature_of` 读 `throw` → `result<T, E>` / `schema_type` 删 `outcome` 分支 / `symbol` 工厂字面量补 `throw: None`（1 处）+ 既有分派与单点回归 |
| `src/api/extract/ts_test.rs`（改） | `Promise<T>` → 内层 `T`（`Promise<string>` / `Promise<void>` / 嵌套边界）、`is_async` 另记、TS 符号 `throw` 恒 `None` + 既有抽取回归 |
| `src/api/mod_test.rs`（改） | AC-3 B 草稿过滤（伴生名 / 真类型 / 冲突丢类型保 op / 名单同源 / 不按后缀猜）/ AC-4 D2 草稿投影（标量 / 容器 / 具名 / 元组 / 泛型壳 / 缺省回落 / TS 不入投影）/ `throw` 草稿写出 / `common.json` 置空与 `parse_common` · `meta.common` 机制保留 / C9 机械改写（`parse_common解析资产为协议名到语言槽位` / `资产键为协议名字而非小写承载键` / `meta携带映射表且与解析点同源` / `bootstrap的outcome草稿原样过写闸` / `bootstrap草稿值位三种形态`；`api/mod_test.rs` 无 `ApiSymbol` 字面量（草稿经抽取面产符号，字面量机械闭合落在 `extract/mod_test.rs` 1 处与 `check_test.rs` 2 处））+ 既有 bootstrap 回归 |
| `src/api/schema_test.rs`（改） | AC-5 `throw` 值位根三处 / 合法形态 / 表外键 / `x-constructor` 禁 `throw` / 值位七根与四个下行口 / `outcome` 表外键 / `throw` 整链过闸 / 映射键派生空表 + `validate_schema存量语料零回归`（红期接受）+ 判据面零改动回归 |
| `src/api/emit/rust_test.rs`（改） | AC-6 Rust 三处两槽（`op_function_type` / `method_signature` / `function_pointer`）/ `T` 缺省 `Result<(), E>` / `E` 经 `value_type` / 两槽原生硬编码（`common_type` 空转）/ `Outcome` 直接渲染夹具改写 / C9 机械改写（`render的outcome为result` / `common_type按表展开且随表变化` / `common_type空表回落普通分派` / `渲染器产品面零硬编码映射串` / `映射规则字段（Outcome）`）+ 既有渲染回归 |
| `src/api/emit/ts_test.rs`（改） | AC-6 TS 两处两槽（`return_text` / `function_type`）/ `T` 缺省 `{ ok: void } \| { err: E }` / `async` 外层 `Promise<…>` 保持 / 两槽原生硬编码 / `Outcome` 边界两处改写 / C9 机械改写（`render的可选参数与outcome信封` / `common_type按表展开且随表变化` / `common_type空表回落普通分派` / `渲染器产品面零硬编码映射串` / `render值声明不套整签名包装`）+ 既有渲染回归 |
| `src/lib_test.rs`（改） | AC-8 契约同源（`Archi.schema.json` 5 个 `$defs` 条目 + `lib.i.rs` 声明副本 + 源码 doc 逐字同文）/ 根出口面零随动 + 既有契约同源与 `is_identifier` / `is_fqn` 回归 |
| `src/api/contract_test.rs`（既有） | `ContractOp.signature` 透传 `throw`（`from_schema` 解包零改动）+ `is_identifier` op 回归 + `verify_companions` 回归 |
| `src/api/paths_test.rs`（既有） | `throw` 非 Rust 关键字 / `field_ident("throw")` 无 `r#` + `is_fqn` op 回归 |
| `src/api/check_test.rs`（既有，判据面零改动） | 判据面零改动回归（`apiUndeclared` / `apiMissing` / 判据词汇与档位逐字不变；spec Module Contract 明说零改动）；仅 `ApiSymbol` 字面量 2 处（`function` / `type_symbol` 工厂）机械补 `throw: None` 作编译闭合，断言零改动 |
| `src/resolve_test.rs` / `src/relation_test.rs` / `src/trace_test.rs` / `src/drift/config_test.rs`（既有，零改动） | 契约 op 回归：`resolve()` / `edge_facts()` / `trace_expand()` · `trace_path()` · `trace_subtree()` · `trace_edge()` / `load_config()` |
| `tests/golden_test.rs`（改：金样重录） | `tests/corpus/emit/**` 10 份 `.golden` 头注释 `common.json@sha256:` 摘要行重录 + 登记完整性 + 既有 golden 断言复跑 |

#### 待测功能

**契约面 · 操作（`Archi.schema.json` 的 9 个 `x-function` 键，按 schema 序）**

- `is_identifier()`: ASCII 标识符判据（`[A-Za-z_][A-Za-z0-9_]*`）——`properties` / `$defs` 的键、操作名、参数名、`owner`、`$ref` 末段名共用这一条实现；入参 `token: string`，返回 boolean
- `is_fqn()`: 元素 FQN 的形态判据——非空、不含路径分隔符与盘符前缀、无空段；FQN 同时充当契约资产的文件名（叶段）与分层目录段；入参 `fqn: string`，返回 boolean
- `resolve()`: 坐标切片——文件 / 目录 / 元素 FQN → 归属、区域四类、三资产在盘、缺口六类、资产落点、一跳邻居；空模型合法（全部归属 `null` 并进 `gaps.unowned`）、三组坐标全空拒绝、超上限一律截断并以 `coverage.truncated` 留痕（`root` + `ResolveInput` → `ResolveReport`）
- `edge_facts()`: 元素对边事实——模型声明（可空）+ 代码实际用到的名字 + 两桶求差 + 命中点 + 取样面大小；未声明的元素对同样是有效查询对象、起点元素不存在才拒绝（`root, from, to` → `PairFacts`）
- `trace_expand()`: 多跳邻域（1..3 跳）——节点 BFS 层序、同层按 FQN 序、边按端点序（同输入逐字节相同）；超节点 / 边上限即截断并以 `truncated` 留痕、计数位仍是真值（`root` + `ExpandRequest` → `ExpandReport`）
- `trace_path()`: 最短依赖链——找不到链回 `found = false` 的报告而不是错误；多解只取一条确定性链、不承诺唯一；起点或终点不存在才拒绝（`root` + `PathRequest` → `PathReport`）
- `trace_subtree()`: 子树聚合——内部 / 入向 / 出向三类边一次算清（`counts` 为真值、清单受上限约束）；层级容器影响面的唯一形态；根元素不存在即拒绝（`root` + `SubtreeRequest` → `SubtreeReport`）
- `trace_edge()`: 元素对边事实的拓扑投影——与 `edge_facts` 同一份对账、以元素对为入口；声明缺席回 `declared = null`（不是错误）；起点元素不存在才拒绝（`root` + `EdgeRequest` → `EdgeReport`）
- `load_config()`: 看护配置唯一读面——读 `<archi_dir>/config.json` 并校验：文件缺失即空配置（零豁免、零报错）；`ignore` 条目按两级锚点二选一、`checks` 必填非空（21 值封闭词表，形态 × 检查项 arity 必须匹配）、`reason` 必填非空白、锚点须为模型内元素 FQN（`known` 给出全集）；旧第三键 `pathRules` 与一切未知键一律拒绝；任一条非法即整份拒绝（`root: string` / `known: array<string>` → `CheckConfig`）

**契约面 · 具名类型（`archi_detail` 返回的 `types` 166 项 = `Archi.schema.json` 的 `$defs`，按 schema 序；34 enum + 132 object，无纯 `$ref` 条目）**

- `ResolveInput`: 坐标查询的入参：三组坐标至少给一组，三组全空由调用方与领域层各自拒（不产出空切片）（files/dirs/elements/includeFiles）
- `ResolveReport`: 一份坐标切片：模型规模、本次覆盖读数、逐文件归属、命中元素的三资产与缺口、资产落点、缺口六类、区域四类（键恒在场，空输入下各数组为空）（model/coverage/matches/elements/assetFiles/gaps/region）
- `ResolveModel`: 模型规模事实：回答「这份切片出自多大的模型」，供调用方判断读数是否可信（elements/withPath/relations）
- `ResolveCoverage`: 本次输入的覆盖读数：`files` 是输入真值，其余是按输入算出的分类计数；超上限只截断出线数组，计数位不受影响（files/owned/unowned/excluded/elements/truncated）
- `ResolveMatch`: 单文件的归属事实：`element = null` 即无主（无主是事实，不是错误）（file/element/via/matched/exists/source/excluded/containsElements）
- `ResolveElement`: 单元素的结构与资产事实：调用方凭它判「这个模块的契约面齐不齐」，不必再逐项调详情（fqn/kind/summary/modelFile/modelLine/path/entry/children/descendants/assets/gaps/neighbors/files）
- `ResolveEntry`: 入口三态的出线形态：`path` 有值是可用入口；`absence` 标合法缺席的两态；`problem` 标形态非法或不在盘（path/absence/problem）
- `ResolveAssets`: 三份资产的在盘事实：`applicable = false`（`composite` 或无 `path`）时三段恒「无路径、不在盘」，调用方 MUST NOT 把它读成缺口（applicable/doc/schema/generated）
- `ResolveAsset`: 单份资产的派生路径与在盘事实：`path` 为 `null` 即这份资产对该元素无落点（不适用），与「有落点但不在盘」是两件事（path/present）
- `ResolveAssetFiles`: 资产落点按四类分组：`model` 是模型声明文件（可多条），其余三份按元素派生（model/doc/schema/generated）
- `ResolveAssetFile`: 单条资产落点（element/path/present）
- `ResolveGaps`: 缺口六类（事实数组，零政策位）：每类是该类的元素 FQN 或文件路径，空数组即该类无缺口（unowned/paths/entries/docs/schemas/generated）
- `ResolveNeighbors`: 邻居汇总组（整棵子树口径）：子树的全部叶子边按对端归组——出向组 = T 内指向 T 外按 `to` 归、入向组 = T 外指向 T 内按 `from` 归，组序按对端 FQN 字典序（dependsOn/dependedBy/truncated）
- `ResolveNeighbor`: 邻居汇总组（出 / 入同形）：一个对端的全部贡献叶子边（target/description）
- `ResolveRegion`: 区域四类：`equal` / `inside` / `partial` 是「路径落在查询目录内」的三个方向，`containing` 是「路径包住查询目录」的祖先方向——`containing` 与 `matches` 是两个键，祖先永不进 `matches`（query/equal/inside/partial/containing/truncated）
- `RegionEntry`: 区域内的元素（`paths` 是命中的 `path` 条目原文，不是归一后的路径）（fqn/paths/children）
- `RegionPartial`: 跨区域边界的元素：两份清单合计为该元素的全部 `path` 条目，故调用方据此判「这个元素横跨了两块目录」（fqn/insidePaths/outsidePaths）
- `ExpandRequest`: 多跳邻域查询的入参（element/direction/depth）
- `PathRequest`: 最短依赖链查询的入参（from/to/direction）
- `SubtreeRequest`: 子树聚合查询的入参：层级容器的直接出入边常为零，聚合读数是它唯一能回答影响面的形态（element）
- `EdgeRequest`: 元素对边事实查询的入参：未声明的元素对同样可查（声明缺席是事实，不是错误）（from/to）
- `TraceNode`: 拓扑节点：已带 `kind` / `summary` / `path`，调用方不必为邻居再调详情（fqn/kind/summary/path/distance）
- `TopologyEdge`: 拓扑边：带模型声明的 `apis` / `types` 两份名字清单，与边事实面的两桶同源（from/to/description/apis/types）
- `FrontierNode`: 收敛点：达到跳数上限仍有未展开边的节点，连同出入度数——调用方据此判「要不要再深一跳」（fqn/out/in）
- `TraceCounts`: 计数位：与三个数组长度对拍；被截断时仍是真值（nodes/edges/frontier）
- `ExpandReport`: 多跳邻域报告：节点按 BFS 层序、同层按 FQN 序，边按端点序——同输入逐字节相同（root/direction/depth/nodes/edges/frontier/counts/truncated）
- `PathReport`: 最短依赖链报告：找不到链回 `found = false`（缺席是事实，不是错误），多解只取一条确定性链、不承诺唯一（from/to/direction/found/nodes/edges/counts）
- `SubtreeEdges`: 子树三类边清单（每类受上限约束；真值见 `SubtreeCounts`）（internal/incoming/outgoing）
- `SubtreeCounts`: 子树三类边计数：不受清单上限影响，故它是唯一可用于「影响面多大」的读数（internal/incoming/outgoing）
- `SubtreeReport`: 子树聚合报告：节点是自身加全部后代（严格 FQN 前缀、FQN 序）（element/nodes/edges/counts/truncated）
- `EdgeReport`: 元素对边事实报告：声明可空、两桶求差、命中点与取样面大小一并给出（from/to/declared/used/usedNotDeclared/declaredNotUsed/nameBlind/occurrences/scannedFiles）
- `TraceOccurrence`: 一条命中点：回答「这个依赖写在哪个文件的哪一行」（file/line/specifier/typeOnly）
- `PairFacts`: 元素对的事实面：声明（可空）+ 两桶求差 + 命中点 + 取样面大小（declared/used/usedNotDeclared/declaredNotUsed/nameBlind/occurrences/scannedFiles）
- `PairDeclared`: 一条关系的模型声明面：说明 + 两份名字清单 + 声明所在位置（description/apis/types/modelFile/modelLine）
- `TraceDirection`: 拓扑遍历方向（三值封闭）：`in` 是「谁依赖我」，`out` 是「我依赖谁」，`both` 两者并集；`trace_path` 只收 `in` / `out`（in / out / both）
- `ArchiDriftKind`: 架构漂移判据词表（十值封闭，线格式 camelCase）：它是漂移条目的唯一分类位，消费方 MUST NOT 另按文案或路径特征猜类别
- `CheckConfig`: 架构域看护配置（两键封闭：`ignore` / `exclude`；文件缺失即空配置）（ignore/exclude）
- `IgnoreRule`: 校验后的一条看护豁免：两级锚点恰一种形态（单元素 `element` 或成对 `from` + `to`，另一形态字段为 `null`——由 `load_config` 校验保证），`checks` 必填非空（21 值封闭词表，须与锚点 arity 匹配），`reason` 必填非空白（element/from/to/checks/reason）
- `ArchiDriftSuppressedEntry`: 被抑制的违例条目（豁免不等于不存在：保留锚点、检查项与理由）（kind/element/from/to/reason）
- `Ancestor`: 一条继承边（`class extends` / `interface extends`；`ns.Base` 的 `ns` 进 `namespace`）（namespace/name）
- `ApiCheckInput`: 判据求值入参（全部借用；零 clone 大结构）（root/elements/relations/contracts/schemas/symbols/doc_present/facts）
- `ApiError`: 接口面错误面（封闭四值）：接口定义是判定的输入资产，资产坏了应「检查不执行、不产出 半真报告」（[`crate::drift::check`] 把它映射进 `CheckError::Syntax` / `Config`， 新增 `Syntax` 变体承接输入文件语法错误）（Io / Contract / Element / Syntax）
- `ApiFindingSeverity`: 判据级档位（封闭二值，纯进程内枚举——零 serde / specta，不进 IPC）：`warn` 产出 提示、`error` 产出提示并阻断门禁（Warn / Error）
- `ApiMeta`: 生成载元（`schema` / `emit` / 索引三处**共用**的一份；MUST NOT 另立第二份）（tool_version/common_digest/schema_uri/common）
- `ApiParam`: 单参数（名字不参与签名比对，仅供 bootstrap 起草与人读）（name/ty/optional）
- `ApiSnapshot`: 一次装载的只读快照（接口投影 / 接口原文 / 代码符号集 / 文档存在性）（contracts/schemas/symbols/doc_present）
- `ApiStatus`: 接口承诺开关（封闭二值；缺省 `Declared`）（declared / none）
- `ApiSymbol`: 一个候选代码符号（bootstrap 与判据共用的中间形态）（name/owner/kind/face/type_only/params/returns/throw/is_async/line/file/visibility）
- `ApiSymbolKind`: 代码符号形态（封闭四值；构造器不单独成值——用 `is_constructor(name)` 判）（Type / Trait / Enum / Function）
- `ApiType`: 归一后的逻辑类型（`Unknown` 使归一仍可比对且显式留痕）（Str / OwnedString / Int / Float / Bool / List / Map / Optional / Named / Unknown）
- `ArchiApiCheck`: 生成物新鲜度的出线事实（`archi_api_check` 出参）（meta/mismatched/orphaned/missing）
- `ArchiApiFinding`: 契约判据条目（`apiFindings[]` 的条目形状）（kind/category/element/target/message/occurrences/tier）
- `ArchiApiFindingKind`: 接口判据种类（封闭十一值；线格式 camelCase）
- `ArchiApiMeta`: 生成载元的出线形态（`ArchiApiCheck.meta`）（toolVersion/commonDigest）
- `ArchiApiRef`: 接口状态与三条路径的线面投影（并列字段，**投影只报文件在案事实**）： - `status` = **接口文件在案**（`declared` ⟺ `<叶段>.schema.json` 在盘（status/contractPath/schemaPath/generatedPath）
- `ArchiApiWriteOutcome`: 生成物写盘结果（`archi_api_generate` 出参）（written/unchanged）
- `ArchiAssetSet`: 模块三份资产的结构面（`assets`）：三段各自 `present`，**MUST NOT 全或全无**（topology/interface/doc）
- `ArchiChangeSummary`: 模型结构 diff 摘要（归档确认面「架构变更」区块的数据源）（elementsAdded/elementsRemoved/relationsAdded/relationsRemoved/diagnostics）
- `ArchiCheckStatus`: 检查结论状态（封闭五值；线格式 `lowercase` 其四 + `noChanges` 驼峰）（clean / errors / warnings / noChanges / skipped）
- `ArchiDependedBy`: 入向汇总组（`dependedBy` 条目）（source/description）
- `ArchiDependsOn`: 出向汇总组（`dependsOn` 条目）（target/description）
- `ArchiDiagnostic`: 结构诊断投影（`line == 0` 表示位置未知）（kind/message/file/line/column）
- `ArchiDiagnosticKind`: 结构诊断种类（封闭十一值：parser 免费五 + 自实现六；线格式 camelCase）
- `DiagnosticKind`: 结构诊断种类（进程内名）：`pub use ArchiDiagnosticKind as DiagnosticKind` 的别名——与 `ArchiDiagnosticKind` 同一枚举（形状读 `$defs.ArchiDiagnosticKind`）
- `ArchiDocAsset`: 文档资产：`<叶段>.md` 的段名与体量（**零正文**）（path/present/bytes/lines/headings）
- `ArchiDriftEntry`: 漂移条目（`errors[]` / `warnings[]` / `model.warnings[]` 共用形状）（kind/from/to/message/occurrences）
- `ArchiDriftModel`: 模型面事实（元素 / 关系计数 + 结构错 + 模型警告）（elements/relations/structuralErrors/warnings）
- `ArchiDriftOccurrence`: 违例命中点（同元素对的全部命中点聚合在一条条目内，不按行铺开）（file/line/specifier/typeOnly）
- `ArchiDriftReport`: 架构漂移检查报告（命令面出线与门禁面 `passed` 派生同源；恒全仓口径）（version/timestamp/root/change/modelHash/model/scan/errors/warnings/suppressed/apiFindings/status）
- `Report`: 架构漂移报告（`drift` 模块的短名出口）：`pub use ArchiDriftReport as Report` 的别名——与 `ArchiDriftReport` 同一类型（形状读 `$defs.ArchiDriftReport`）
- `ArchiElement`: 元素投影（`modelFile` / `modelLine` 指向声明表头，可直接 `edit`）（fqn/kind/path/summary/metadata/modelFile/modelLine/mark/api/entry/doc）
- `ArchiElementBrief`: 元素薄条目（`archi_search` 的检索条目 / 候选与画像面的公共投影；`module_overview` 退役后不存在「省略元素即看全量薄概览」的形态）（fqn/kind/api/summary/hasPath）
- `ArchiExcludedFile`: 被排除的文件（逐条留痕，MUST NOT 静默丢弃）（file/rule）
- `ArchiFileEntry`: 文件树条目（七字段按声明序出线；扁平、无嵌套）（path/name/kind/mark/owners/contains/exists）
- `ArchiFileTree`: 文件树数据（扁平条目数组、`path` 字节序、确定性；不产 `""` 根条目）（entries）
- `ArchiGraph`: 画布数据（停摆判据 = `diagnostics` 非空；停摆态 `elements` / `relations` 恒空）（elements/relations/diagnostics）
- `ArchiInterfaceAsset`: 接口资产：`<叶段>.schema.json` 的键名摘要、形状分布与一句话判读（**零 content**）（path/present/bytes/ops/classes/types/reexports/categories/abstract/reexportedAs）
- `ArchiReexportAlias`: 接口面的一跳再导出别名：本元素的名字被哪个祖先元素以何别名再导出（name/element/alias）
- `ArchiMatchedElement`: 按元素聚合的归属结果（元素 FQN 字典序、`files` 路径字典序）（element/files）
- `ArchiModuleDetail`: 单元素详情（定位工具的响应面；与 IPC `archi_module` 同一投影）（element/dependsOn/dependedBy/children/doc/api/resolvedEntry/fileHash/assets/reading）
- `ArchiModulePage`: 单元素关系图页（`archi_module` 的返回）：`detail` / `slice` / `rollup` 三段嵌套——`detail` 与 agent 工具 `archi_detail` 同一投影，`slice` 为子树切片（`subtree_slice` 的投影）、`rollup`…（detail/slice/rollup）
- `ArchiModuleSlice`: 子树切片（`ArchiModulePage.slice` 的值位容器）：`elements` 含子树 T 成员与跨界端点、`relations` 为触及 T 的叶子边（elements/relations）
- `ArchiModuleRollup`: 汇总组（`ArchiModulePage.rollup` 的值位容器）：出 / 入向各一串，组序按对端 FQN 字典序（outgoing/incoming）
- `ArchiRollupGroup`: 汇总组：整棵子树与一个外部对端之间的全部叶子边（组内 `apis` / `types` 并集去重字典序；`edges` 列贡献叶子边；`description` 为贡献子边拼接串）（target/description/apis/types/edges）
- `ArchiRollupEdge`: 汇总组的贡献叶子边（`ArchiRollupGroup.edges` 的值位容器）（from/to）
- `ArchiRelation`: 关系投影（`reason` 本期恒 `null`，`exempt` 场景的呈现载体）（from/to/description/mark/reason/apis/types）
- `ArchiResolvedEntry`: 入口解析结果（`resolvedEntry`；三字段皆不省略）（path/absence/problem）
- `ArchiScanReport`: 扫描面事实（枚举 / 排除 / 归属 / 留痕）（scannedFiles/excluded/unmatchedFiles/matched/unresolved）
- `ArchiSearchResult`: 检索结果（薄条目 + 入口文档路径串）（elements/doc）
- `ArchiTopologyAsset`: 拓扑资产：元素在模型里的声明位置与出入汇总组数（整棵子树口径；键名 `in` 是 Rust 关键字，故字段名带后缀、 线格式由 `rename` 出线）（file/line/out/in）
- `ArchiUnresolvedFile`: 不可判定的文件 / 导入（留痕，MUST NOT 冒充违例）（file/specifier/message）
- `ArtifactDiff`: 三类差异（进程内类型；出线由 [`super::artifact_check`] 投影为 `ArchiApiCheck`）（mismatched/orphaned/missing）
- `ArtifactWriter`: 生成物写盘端口（**纯类型**：本 crate 仍零写盘、零 spawn、零 IO，实现由壳层注入）
- `BootstrapDrafts`: 起草的两段文本（**唯一返回形**，CLI 与 agent 工具两个出口共用同一份内容）（schema/doc）
- `CheckError`: 判定域错误面（封闭四值）：取消与失败面必须**可辨**——runner 靠 `Stopped` 映射 `fault = Some(RunFault::Stopped)`（Stopped / Config / Scan / Syntax）
- `CheckInput`: 判定入参（观察根 + change 上下文 + 取消标志）（root/change/cancel）
- `CommonRule`: 跨语言映射规则的一条（`common.json` 解析后的内存形态）。资产键 = 协议名字（与 `ApiType` 变体名同形）；本类型的语言槽位是「协议在目标语言里就地展开成什么文本形」的唯一承载（D54 ① / D57 ①）。规则表本期置空（`{}`；机制与查表位保留）——`degraded` / `note` 只作留痕，不驱动渲染（rust/typescript/degraded/note）
- `ConfigError`: 看护配置错误面（二态）：JSON 语法错（`Syntax`）与语义 / 形态错（`Invalid`）可辨—— 语法错在门禁面转为失败结论（可反馈修复），语义错仍按配置非法中止（Syntax / Invalid）
- `Contract`: 一份接口定义的内存投影（手写真相的读面形态）（fqn/title/file/ops/classes/public_surface/public_classes/types/reexports/op_reexports）
- `ContractOp`: 一个操作 + 其签名（`properties.<op>.x-function` 解包后的值）；op reexport 键无 `x-function`，`signature` 恒 `{}`、`reexport` 记目标（id/line/signature/reexport）
- `DeleteSet`: 删除动作的唯一入参形态：待删元素集 + 待删关系对集（elements/relations）
- `DependencyEdge`: 跨元素依赖事实（已剔除同元素内边；目标不可归属的边不在此列）（from/to/file/line/specifier/type_only/names/type_names/name_blind/reexport）
- `Diagnostic`: 结构化诊断（`line == 0` 表示位置未知——serde 自定义错误无 span 时的表达）（kind/message/file/line/column）
- `EdgeMark`: 边标记（封闭四值；本期生产者恒 `None`）（none / unfulfilled / crossKind / exempt）
- `EditError`: 写面错误：失败的判据（封闭枚举）+ 当前事实（kind/facts）
- `EditErrorKind`: 写面判据（封闭二十三值：前置组二十一 + 自证组二）
- `EditWarning`: 一条写面 warning：判据词 + 档位词 + 判据句与下一步（kind/severity/message）
- `Element`: 单个架构元素（fqn/kind/api/entry/path/doc/summary/metadata/file/line）
- `ElementFacts`: 一次判定所需的元素级事实（构建后只读）
- `ElementKind`: 元素种类（封闭三值；线格式小写词）（package / module / composite）
- `ElementSpec`: 元素写回规格：`fqn` + 可写字段的三态 + `kind`（新建判别）+ 内联出边 + 落点 + 乐观锁（fqn/kind/api/entry/path/doc/summary/metadata/relations/file/create/expect）
- `EmitTarget`: 单份生成物的渲染目标（语言 + 入口形态 + 透传查表）（kind/form/is_public/modules）
- `EntryAbsence`: 入口解析缺席的两态（封闭二值；线格式小写词）：`undeclared` = 未声明（设计阶段， 由 `apiEntryMissing` 报）、`disabled` = 模型写了 `entry = "none"`（明说无入口，零判据）（undeclared / disabled）
- `EntryForm`: 入口形态（封闭三值）：只由**入口自身**派生（[`form_of`]），供 `EmitTarget.form` （入口形态投影；TS specifier 由入口到入口派生，见 [`ts_import_specifier`]）（Crate / SubdirModule / SingleFile）
- `EntryProblem`: 入口不可用的理由（封闭二值）：与 `apiEntryMissing` 的两条理由一一对应（形态 / 存在）（Malformed / NotOnDisk）
- `EntryState`: 入口解析的结论（封闭三态：有值 / 不可用 / 缺席）（Resolved / Invalid / Absent）
- `ExcludeSet`: 编译一次复用的排除矩阵：默认规则在前、配置追加在后（**追加不替换**）；规则 原文表与 `GlobSet` 命中下标一一对齐（最小下标优先 = 默认规则优先，确定性）
- `ExportKind`: 导出面的类别（统一导出模型：`properties` 的键只有三种落点）（Class / Function / Type）
- `ExportSurface`: 单文件的导出面（[`extract_surface`] 两遍语句遍历的产物）（symbols/named/star/declarations/imports/default_declaration）
- `FileEntryKind`: 文件树条目的形态（封闭二值）（dir / file）
- `FileTreeMark`: 文件树节点的归属标记（封闭四值；优先级单值 `elementRoot > member > containsElements > none`）（elementRoot / member / containsElements / none）
- `FixScope`: 处置对象（封闭九值，**纯进程内枚举**——零 `Serialize` / 零 `specta::Type` / 零报告键， 与私有 `Principle` / `tier` 同类）：一条判据「该改哪个对象」
- `FixTarget`: 处置落点的层（封闭二值，纯进程内枚举）：[`FixScope::layer`] 的值域，也是反馈文本的 **段序**（`ALL` 的顺序即 `FIX_HINT` 的行序，拓扑段恒在前）（Topology / Registry）
- `GeneratedFile`: 应生成物（内存载体）：写盘归工具 crate，本类型只承载「应生成什么」（path/content）
- `GeneratedKind`: 生成物种类（封闭二值）（Rust / TypeScript）
- `ImportBinding`: 一条顶层 import 绑定（本地名 → 来源；只供继承解析，不产 API 符号）（imported/namespace/specifier）
- `ImportFact`: 两套解析器的共同产出形状（单条 import 事实）（specifier/line/type_only/names/type_names/name_blind/reexport）
- `Language`: 源文件语言（封闭三值；按扩展名判定）（Rust / TypeScript / Unknown）
- `Model`: 聚合后的完整模型（多文件合并，声明序保留）（elements/relations）
- `ModelDiff`: 两模型结构差异（全零即等价）（elements_added/elements_removed/relations_added/relations_removed）
- `ModelGraph`: 内存架构图（唯一构建点产物；非 `Clone`——单点持有语义）
- `ModelWrite`: 待落盘产物（绝对路径 + 全文 + 写后内容哈希）（file/content/hash）
- `ModuleRef`: 一条透传目标的三项事实（D40 的唯一承载形态）：Rust 侧读 [`ModuleRef::module_path`] 与 [`ModuleRef::is_public`]、TS 侧读 [`ModuleRef::ts_specifier`]，互不派生（module_path/ts_specifier/is_public）
- `NamedExport`: 一条具名 re-export（`export { A, B as C } from './x'` 里的一个 specifier）（local/exported/specifier/type_only）
- `Neighborhood`: 1-hop 邻域三项（出边 / 入边 / 直接子元素）（depends_on/depended_by/children）
- `NodeMark`: 节点标记（封闭两值；结构错不入标记——结构错一律停摆）（none / unfulfilled）
- `OpReexport`: op reexport 的目标：目标元素 FQN + 目标 op 名（`properties.<k>` 外部 op 指针 `#/properties/<op>` 的投影）（target_fqn/op）
- `Owner`: 归属结果（封闭二值）（Element / None）
- `OwnerIndex`: 归属索引（构建一次复用）：归一后的 `(元素 FQN, 前缀)` 条目表 + 生成物入口索引
- `ParseOutcome`: 解析产物：模型 + 诊断（单次加载单次诊断，不做首个错误短路）（model/diagnostics）
- `Position`: 类型出现的位置（**位置词汇的唯一落点**，D43）（Param / Return / Field）
- `Relation`: 单条关系（`from -> to`）（from/to/description/apis/types/file/line/span）
- `RelationSpec`: 内联出边的唯一入参形态：`to` + 三态字段（`desc` / `apis` / `types`）+ 动作（to/desc/apis/types/action）
- `RelationTally`: 内联出边四态计数（四者之和恒等于入参 `relations` 长度）（created/updated/deleted/unchanged）
- `Reorder`: 一次写回顺带搬迁的块回报（恒在场：零值也写 `{"moved":0,"blocks":[]}`）（moved/blocks）
- `RollupEdge`: 汇总组的贡献叶子边（crate 内图面类型，模型 `(from, to)` 序）（from/to）
- `RollupGroup`: 整棵子树口径的邻居汇总组：子树与一个外部对端之间的全部叶子边（`apis` / `types` 并集去重字典序；`edges` 列贡献叶子边）（target/description/apis/types/edges）
- `RustError`: Rust 清单面错误（二态）：TOML 语法错（`Syntax`）与清单语义 / 缺项（`Invalid`）可辨 ——语法错在门禁面转为失败结论，语义错仍归扫描硬失败（Syntax / Invalid）
- `RustResolver`: Rust specifier 解析器（crate 清单 + 模块路径 → 文件表 + 建树期 `unresolved`）
- `ScanInput`: 扫描入参（观察根 + 可选文件白名单 + 配置排除 + 取消标志 + 已建好的模型元素表）（root/files/exclude/elements/cancel）
- `ScanOutcome`: 扫描产出（事实面）（report/edges）
- `SearchOutcome`: 检索结果（元素 FQN 清单 + 资产路径串）（element_fqns/doc）
- `SearchScope`: 检索范围（封闭三值）（elements / doc / all）
- `SourceParser`: 单文件解析契约（关联函数，无接收者）：产出诊断不带文件身份（`file` 留空）， 由聚合层回填该文件的 repo 相对路径
- `SourceSpan`: 源文本字节区间（进程内，不进线面、无 serde）（start/end）
- `StarExport`: 一条通配 re-export（`export * from './x'`）（specifier/type_only）
- `SubtreeRollup`: 出 / 入向两组汇总组（组序按 `target` 字典序；crate 内图面类型）（outgoing/incoming）
- `SubtreeSlice`: 整棵子树切片（crate 内借用视图 `SubtreeSlice<'a>`）：T（`tree`）、T ∪ 跨界端点（`members`）与触及 T 的三桶叶子边（tree/members/internal/incoming/outgoing）
- `SymbolFace`: 符号在目标语言模块里的含义面（**导出类型轴**，与声明形态 [`ApiSymbolKind`] 正交）。TS 由导出形态的 AST 判定：`export function` / `export const f = (…) => …` 是 `Value`，`export interface` / `export type` 是 `Type`，class 与 enum 两者兼有；`export type {…}` 的透传经 [`SymbolFace::type_only`] 取交集。Rust 由声明形态判定（函数 `Value`、struct / enum `Both`、trait / type 别名 `Type`）——语言差异只在取数面，判据侧统一读本轴（Type / Value / Both）
- `TomlParser`: TOML 源解析器（[`SourceParser`] 的唯一实现）
- `TsResolver`: TS / JS specifier 解析器（观察根 + 就近 tsconfig 缓存 + 按配置树缓存的 resolver）
- `TypeDecl`: 一个顶层 class / interface 声明的继承元数据（只供取数器解析祖先，不是 API 面）（name/line/is_interface/declares_constructor/ancestors/members/type_only）
- `Visibility`: 可见性（封闭四值，bootstrap 剪枝的机械判据）（External / CrateOnly / Unused / TestOnly）
- `WriteAction`: 写面动作（封闭二值）：内联出边的 `action` 与两写工具的顶层 `action` 共用这一份词表（Upsert / Delete）
- `WriteCounts`: 元素 / 关系计数（本文件 `counts` 与全模型 `model` 共用一形）（elements/relations）
- `WriteOutcome`: 计划层产物：待落盘三元组 + 反馈面（`warnings` 恒在场，空数组 = 无异常）（write/warnings/changed/created/relations/counts/model/reordered）

**本次变更的 crate 内面与行为面（`design.md` C1–C10 + 「crate 内面改动（非契约面）」两表 + 数据模型 + spec delta）**

- `rust::extract_file` / `rust::extract_crate` / `rust::walk_items`（私有）: `walk_items` 增 `syn::Item::Type` 臂 → `push_type(…, ApiSymbolKind::Type, SymbolFace::Type, …)` + `mark_declared_pub`（必调）+ `returns = convert_type(&item_type.ty)` 回填；`extract_file` 与 `extract_crate` 共用 `walk_items`，一处分支两头生效；`file: file.to_owned(),` 恰 2 处、`fn walk_items(` / `fn function_symbol(` / `fn push_type(` 各恰 1、四内部函数零 `pub fn`、`Visibility::*` 恰 23、6 退役词零命中、`syn::parse_file` 恰 4、零 `regex`
- `rust::push_type`（私有）: 第 4 形参 `face: SymbolFace`（8 → 9 形参），体内 `match kind` 的 face 映射删除；四调用点各传（Struct → `Both` / Trait → `Type` / Enum → `Both` / Type → `Type`）
- `rust::quote_like`（私有）: 增 `syn::Type::BareFn` 臂——`fn(<inputs>)[ -> <output>]`，`&str` 经既有 Reference 臂；`convert_type` 不动 ⇒ `Type::BareFn` 仍落 `Unknown(quote_like(ty))`，嵌套深一层实参不求值（`fn(&str) -> Option<u8>` → `fn(&str) -> Option`）
- `rust::function_symbol_with`（私有）: 返回位外层路径末段 `Result` ∧ 类型实参 ≥2 → `returns = convert_type(A)`、`throw = Some(convert_type(B))`；单参 `Result<T>` 不拆（整型落 `Named("Result")`、`throw = None`）；`ReturnType::Default` → `returns = Unknown("()")`、`throw = None`；`ApiSymbol` 字面量补 `throw`
- `rust::convert_type`（私有）: 删 `"Result"` 分支（非返回位 `Result<…>` 落 `_ => Named("Result")`）；其余映射不变
- `extract::normalize_signature`: 读 `throw`——有 → `fn(params) -> result<T, E>`（`T = render(returns)`、`E = render(throw)`）；无 → 原形；`is_async` 不参与
- `extract::signature_of`: 契约侧读 `x-function.throw`（同短形 `result<T, E>`；无 `throw` 原形；缺 `returns` 仍 `()`）；`ApiSymbol.throw: Option<ApiType>` / `ApiType` 删 `Outcome` 变体（11 → 10） / `render` 删 `result<…>` 臂 / `schema_type` 删 `outcome` 分支 / `ApiSymbolKind::Type` · `SymbolFace` · `ApiSymbol.returns`·`throw` doc 同文（DD16）
- `ts::convert_type`（私有）: `"Promise"` 分支改 `generic_argument(reference, 0)`（`Promise<T>` → 内层 T；`is_async` 另记）；`ApiSymbol` 字面量 3 处补 `throw: None`
- `schema::validate_schema` / `verify_defs`: `visit_function_value_roots` 加第三根 `throw`（R1 / R2 / R4 共用入口）；`verify_class_members` 的 `x-constructor.x-function` 加 `throw` 禁项（与 `returns` / `async: true` 同款文案「构造没有错误通道」）；`protocol_value_keys()` 经空表派生归零（`outcome` 成值位表外键）；闸数九道 / 判序 / 其余判据零改动
- `emit::rust::render`: `op_function_type` / `method_signature` / `function_pointer` 读 `op.signature` / `function` 的 `throw` → `Result<T, E>`（`E` 经 `value_type(throw, Position::Return, common)`、`T` 缺省 `()` → `Result<(), E>`；`method_signature` 的 `returns == "()"` 早退分支在 `throw` 存在时不折叠）；两槽模板**原生硬编码**（不经 `common.json`）；`common_type` 保留空转（空表恒 `None`）
- `emit::ts::render`: `return_text` 读 `throw` → `{ ok: T } | { err: E }`（`T` 缺省 `void`；`async` 外层 `Promise<…>` 既有规则保持）；`function_type` 经 `return_text` 获同一形态（其 `common_type(function, …)` 整签名包装查表保留空转）；`common_type` 空表恒 `None`
- `api::bootstrap` / `schema_draft`（私有） / `draft_function`（私有） / `entry_type`（私有，新增） / `json_type`（私有）: `schema_draft` 签名逐字不变（字面恰 1 处），体内现算 `companions`（`owner` 空 ∧ `Function` ∧ `!is_constructor` → `naming::function_alias`），非 Function 循环过滤同名（丢类型保 op）；类型条目按 `kind == Type ∧ face == Type ∧ returns 非缺省`（`Unknown("")` / `Unknown("()")` 缺省）分派 `entry_type`（`Str`/`OwnedString` string、`Int` integer、`Float` number、`Bool` boolean、`List` items 走 `json_type`、`Map` additionalProperties 走 `json_type`、`Optional` 折平、`Named` → `{"x-common":{"note":"待剪枝：类型别名 → <name>"}}`、`Unknown(raw)` → 既有「待剪枝：raw」）；`draft_function` 见 `throw` 写 `"throw": <json_type(throw)>`（与 `"async": true` 同款）；`json_type` 删 `Outcome` 臂；`extract::extract_element(` 恰 2 处不动
- `api/common.json` / `CommonRule`: 内容置 `{}`（文件、`parse_common`、`meta.common`、`common_digest` 机制保留；`protocol_value_keys()` 归零、`outcome` 不再合法）；`common_type` 两侧保留空转（空表恒 `None`）；`CommonRule` doc 同文（DD16 ③）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `extract_file的type别名抽取` | 正向 | `pub type Count = u32;`（顶层）→ 恰 1 条符号：`name = "Count"`、`kind = Type`、`face = SymbolFace::Type`、`visibility = External`、`returns = ApiType::Int`、`owner = None`、`params = []`、`throw = None`、`is_async = false`、`line == line_at(source, "pub type Count")`、`file = "crates/x/src/lib.rs"`；同源 `pub struct S;` + `pub type Alias = u8;` 共存 → `S.face == Both` / `Alias.face == Type`（同 `kind = Type` 两种 face，kind→face 非单射） | 新增 |
| `extract_file的type别名可见性四值` | 边界 | `pub(crate) type T = u8;` → `CrateOnly`；私有 `type P = u8;` 不入符号集；`#[cfg(test)] mod tests { pub type T = u8; }` → `TestOnly`；`pub(super) type A = u8;` / `pub(in crate::x) type B = u8;` 不入集（沿用既有 restricted 语义）；`pub mod inner;` + `inner.rs` 含 `pub type Alias = u8;` → `Alias` `External`；对照内联私有 `mod hidden { pub type H = u8; }` → `H` `CrateOnly`；对照私有文件模块 `mod inner;`（无 `pub use` / glob 边）⇒ `CrateOnly`（既有 `walk_modules` 可达性；口径见 `## 不可测试项 6`） | 新增 |
| `extract_crate的type别名重导出路径` | 正向 | 夹具 B：`pub mod inner;` + 根 `pub use inner::Alias;`（Name 叶）→ `Alias` 恰 1 条、`visibility = External`（原地升级不克隆）、`kind = Type` / `face = Type` / `returns = Int` 保持；夹具 C：`pub use inner::Alias as B;`（Rename 叶）→ `Alias` 与 `B` 两条在案（克隆），均 `Type` / `Type` / `Int` | 新增 |
| `extract_crate的type别名glob提升` | 正向 | 仿既有夹具：`#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;`，`lib.i.rs` 写 `pub type IsIdentifier = fn(&str) -> bool;` → `IsIdentifier` 经 `mark_declared_pub` 提升为 `External`、`face = Type`、`returns = Unknown("fn(&str) -> bool")`、`file` 指 `.../lib.i.rs`；对照漏调 `mark_declared_pub` 会停在 `CrateOnly`；源码自证 `include_str!("rust.rs")` 含 `mark_declared_pub(collected, index, module, &item_type.vis, in_test)` | 新增 |
| `extract_crate与extract_file的type别名同源` | 边界 | 单文件源含 `pub type Count = u32;`（无 `mod`）→ `extract_crate` 与 `extract_file` 符号集逐字段相等（含 `kind` / `face` / `returns` / `throw` / `line` / `visibility` / `file`） | 新增 |
| `extract_file的barefn原文` | 修改 | `pub type Pred = fn(&str) -> bool;` → `returns = Unknown("fn(&str) -> bool")`；`pub type Thunk = fn();` → `Unknown("fn()")`；`pub type Map = fn(&str) -> Option<u8>;` → `Unknown("fn(&str) -> Option")`（深一层实参不求值，近似如实断言）；`pub fn apply(cb: fn(&str) -> bool)` 参数同 `Unknown("fn(&str) -> bool")`；既有 `f_never(input: fn())` 仍过且 `raw == "fn()"`（不再 `?`） | 修改 |
| `extract_file多行签名ast归一` | 修改 | 跨 5 行签名 `pub fn f(… ) -> Result<String, String>` → `params.len() == 2` 不变；返回位拆分：`returns = OwnedString`、`throw = Some(OwnedString)`（不再 `Outcome(OwnedString)`）；按行截取反例断言不变 | 修改 |
| `extract_file的api_type映射表` | 修改 | 14 例逐项复跑：`f_result(v: Result<u8, String>)`（非返回位）→ `Named("Result")`（不再 `Outcome(Int)`）；其余 13 例不变（`&str`/`String`/`&'static str`/整数族/`f64`/`bool`/`&[u8]`/`Vec`/`Option`/`BTreeMap`/`Custom`）；所有函数 `throw = None` | 修改 |
| `extract_file无法归类类型留痕` | 修改 | `f_impl` / `f_tuple` / `f_never` 仍 `Unknown` 且原文非空；`f_boxed` / `f_assoc` 仍 `Named("Box")` / `Named("Item")`；补断言 `f_never` 的 `raw == "fn()"`（BareFn 真签名） | 修改 |
| `extract_file的return位Result拆分` | 正向 | `pub fn run() -> Result<u32, String>` → `returns = Int`、`throw = Some(OwnedString)`；`pub fn listy() -> Result<Vec<u8>, String>` → `returns = List(Int)`、`throw = Some(OwnedString)`；`pub fn named() -> Result<Config, Err>` → `returns = Named("Config")`、`throw = Some(Named("Err"))`；参数断言不变 | 新增 |
| `extract_file的Result边界` | 边界 | 单参 `pub fn only() -> Result<u32>` 不拆：`returns = Named("Result")`、`throw = None`（Q2 / DD8）；无实参 `pub fn bare() -> Result` → `returns = Named("Result")`、`throw = None`；`pub fn empty()`（`ReturnType::Default`）→ `returns = Unknown("()")`、`throw = None`；非返回位 `pub fn take_ref(v: &Result<u32, String>)` → 参数 `Named("Result")` | 新增 |
| `rust侧走ast不截行且零正则` | 回归 | 源码自证 `include_str!("rust.rs")`：`syn::parse_file` 恰 4 处；`regex` / `Regex` 零命中；行为面多行签名参数全取 | 回归 |
| `rust侧visibility值域三值且零unused` | 回归 | `Visibility::External` 7 / `CrateOnly` 6 / `TestOnly` 10 合计恰 23；`Visibility::Unused` 零命中；零 `.test.` 字面量；新臂不写 `Visibility::` 字面量（由合计 23 锁定） | 回归 |
| `file形参保持私有与face形参` | 边界 | 源码自证（剔注释行计数）：`file: file.to_owned(),` 恰 2；`fn walk_items(` / `fn function_symbol(` / `fn push_type(` 各恰 1；`pub fn walk_items` / `pub fn push_type` / `pub fn function_symbol` / `pub fn walk_modules` 零命中；`push_type(` 调用点恰 4 且分别传 `SymbolFace::Both`（Struct / Enum 两处）与 `SymbolFace::Type`（Trait / Type 两处）；`face: match kind` 零命中（体内 kind→face 映射已删） | 修改 |
| `退役名在rust_rs源码面零命中` | 回归 | 6 个退役词（含注释）零命中：`upgrade_reexported` / `collect_reexports` / `collect_glob_types` / `glob_types` / `wildcards` / `reexported`；`walk_modules` 签名无 `wildcards`，`UseTree::Glob` 分支记完整 `stack` 段 | 回归 |
| `rust侧零本地位置表且类型词汇同源` | 回归 | `rust.rs` 零 `enum Position`、零短形拼装；四类 Rust 形态映射到 `Str` / `Int` / `Bool` / `List` 同逻辑词汇 | 回归 |
| `rust侧源码doc抽取面口径` | 边界 | 源码自证 `include_str!("rust.rs")` 模块头抽取面段含 `pub type → 类型（face = Type）`；`quote_like` doc 含 BareFn 一句；抽取面其余句零改动（AC-8） | 新增 |
| `extract_crate管线次序与退役名零命中` | 回归 | 既有夹具复跑：`LocalArchiCheck` / `file_stem` / `ask_validate` / `S` / 继承默认方法 `External`；`Named` `CrateOnly`；符号数 8；管线次序不变；退役名零命中 | 回归 |
| `normalize_signature全api_type十值` | 修改 | `ApiType` 十变体逐值归一短形：`str` / `String` / `int` / `float` / `bool` / `list<list<str>>` / `dict<String>` / `optional<X>` / `Y` / `?$T`；十结果两两不等；不再含 `Outcome` / `result<bool>` 项（11 → 10） | 修改 |
| `normalize_signature的throw短形` | 新增 | 带 `throw = Some(Str)` + `returns = Int` → `fn() -> result<int, str>`；带参数与嵌套类型（`returns = List(Str)`、`throw = Named("E")`、一个 `Str` 参数）→ `fn(str) -> result<list<str>, E>`；无 `throw` → `fn() -> int` 原形；`is_async = true` 不改变带 `throw` 短形（仍 `result<…>`） | 新增 |
| `normalize_signature与signature_of同短形（含throw）` | 修改 | 代码侧 `ApiSymbol { params: [Str], returns: Int, throw: Some(OwnedString) }` 与契约侧 `{"params":[{"name":"a","schema":{"type":"string"}}],"returns":{"type":"integer"},"throw":{"type":"string"}}` 均出 `fn(str) -> result<int, String>`；无 `throw` 两侧均 `fn(str) -> int`；既有 optional / 缺参缺返回对照复跑 | 修改 |
| `signature_of的throw读取` | 新增 | 裸形态 `{"params":[],"returns":{"type":"integer"},"throw":{"type":"string"}}` → `fn() -> result<int, String>`；`{"x-function":{…}}` 包裹形态同形；缺 `returns` + 有 `throw` → `fn() -> result<(), String>`（`T` 缺省 `()`）；`throw = {"$ref":"#/$defs/Err"}` → E 为 `Err`；`optional: true` 参数 + `throw` → 仍 `optional<T>` | 新增 |
| `schema_type的outcome分支退役` | 修改 | `schema_type({"outcome":{"type":"string"}}, Position::Return)` → `Unknown("")`（无 `type` 键，outcome 键不再被识别）；`schema_type({"outcome":{"type":"string"},"type":["string","null"]}, Return)` → `Optional(OwnedString)`（nullable 分支接管，不再包 `Outcome`）；`{"outcome":…,"$ref":"#/$defs/T"}` → `Named("T")`（`$ref` 仍先）；源码自证 `api/extract/mod.rs` 代码面 `schema.get("outcome")` 零命中 | 修改 |
| `schema_type判序ref先于nullable` | 修改 | `$ref` + `type: ["string","null"]` → `Named("T")`（保留）；删除旧 `outcome` 先于 nullable 的断言；outcome 退役行为由上一行覆盖 | 修改 |
| `render短形十值全可辨` | 修改 | 十值逐项短形与 `normalize_signature` 观测；十结果两两不等；`Named("T")` 与 `Unknown("T")` 的 `?` 前缀可辨；不再含 `Outcome` / `result<bool>` | 修改 |
| `短形词汇只在render一处` | 修改 | `emit/{rust,ts}.rs` / `check.rs` 对 `ApiType` 零引用；`match ty` 只在私有 `render` 1 处；`result<` 短形拼装仅在 `normalize_signature` / `signature_of`（不再由 `render` 产） | 修改 |
| `ApiType十变体与ApiSymbol字段面` | 修改 | `ApiType` 变体恰 10（无 `Outcome`；`api/extract/mod.rs` 代码面 `ApiType::Outcome` / `Outcome(` 零命中）；`ApiSymbol` 字段面 12 项（`name/owner/kind/face/type_only/params/returns/throw/is_async/line/file/visibility`；`owner` 可选，`required` 11 项含 `throw`），`throw` 紧跟 `returns`；本文件 1 处 `ApiSymbol` 字面量（`symbol` 工厂）补 `throw: None`（编译闭合） | 修改 |
| `normalize_signature定义与消费各单点` | 回归 | `pub fn normalize_signature` 恰 1 处；`check.rs` 零消费；`api/` 内 `fn normalize_signature` 恰 1 处；不直连语言取数器 | 回归 |
| `schema_type与signature_of调用面单点` | 回归 | `pub fn schema_type` / `pub fn signature_of` / `pub fn normalize_signature` 各恰 1 处；`check.rs` 零本地归一、零 `anyOf` / `null` 直配 | 回归 |
| `schema_type与nullable既有分派回归` | 回归 | 十类型分派 / nullable 三分支保位置语义 / 非对象四形态 `Unknown("")` / 未知 type 原样留痕 / 超长 type 不截断 / 纯 null 与嵌套元素位 / `schema_type与emit的射程边界` 既有断言复跑 | 回归 |
| `extract_file的参数与返回类型` | 修改 | `Promise<string>` → `returns = Str`（内层 T）、`is_async = true`（不再 `Outcome(Str)`）；`Promise<void>` → `Unknown("")` 且 `is_async = true`；可选参数 `b?: number` → `Float` + `optional = true` 不变；TS 不产 `OwnedString` / `Int` 断言保留 | 修改 |
| `extract_file的箭头函数为操作` | 修改 | `export const g = async (x: string): Promise<string> => x;` → `returns = Str`、`is_async = true`（不再 `Outcome`）；箭头 / 函数表达式 / 字面量初始化式断言不变 | 修改 |
| `extract_file的Promise边界` | 边界 | `Promise<string> \| null` → `Optional(Str)`（union 外层可空）；`Promise<Promise<string>>` → `Str`（内层递归）；`Promise<Record<string, number>>` → `Map(Float)`；`Promise<T>` 无实参 → `Unknown("")`（`generic_argument` 兜底） | 新增 |
| `TS抽取符号的throw字段恒None` | 修改 | `ts_test.rs` 无 `ApiSymbol` 字面量（只经 `find` 读符号，无须字面量补字段）；TS 抽取面产出的每个符号 `throw` 恒 `None`（`Promise<T>` 只改 `returns` / `is_async` 两轴）；`Promise` 相关测试不再引用 `ApiType::Outcome`；`api/check_test.rs` 的 2 处工厂字面量补 `throw: None` 归 check_test 回归行 | 修改 |
| `TS抽取既有面回归` | 回归 | 既有 TS 抽取断言复跑（export function / type / interface / class / 继承 / 隐式构造器 / knip / 异常报文）；源码自证 `ts.rs` 代码面 `Outcome` 零命中 | 回归 |
| `parse_common解析资产为协议名到语言槽位` | 修改 | `parse_common(COMMON_JSON)` → `Ok(empty map)`；`meta().common.is_empty()`；`protocol_value_keys()` 为 `[]`；`COMMON_JSON` 经 `include_str!("common.json")` 仍编译期内嵌；`common.json` 内容解析为空对象 `{}`；机制保留：`parse_common` 四类坏形态 / 缺语言仍 `Err`（既有两条用例复跑），`meta.common_digest` 随新内容独立重算（`meta三常量形态` 复跑） | 修改 |
| `资产键为协议名字而非小写承载键` | 修改 | 空表下 `rules.contains_key("Outcome") == false` 且 `rules.contains_key("outcome") == false`（零规则键）；`protocol_key("Outcome") == "outcome"` / `protocol_key("outcome") == "outcome"` 换算单点保留；零协议键（`protocol_value_keys()` 空） | 修改 |
| `meta携带映射表且与解析点同源` | 修改 | `meta().common == parse_common(COMMON_JSON)` 且 `meta.common.is_empty()`；`common_digest` 与独立重算 `sha256("{}")` 相等；三处产出物载元一致（`meta幂等且三处产出物载元一致` 复跑） | 修改 |
| `bootstrap伴生名过滤_IsIdentifier` | 新增 | 临时元素入口 `#[path="lib.i.rs"] mod api_gen; pub use api_gen::*;` + 同级 `lib.i.rs` 写 `pub type IsIdentifier = fn() -> bool;` + 入口 `pub fn is_identifier() -> bool` → `bootstrap` 草稿 `$defs` 与 `properties` 均无 `IsIdentifier`；`properties.is_identifier.x-function` 在案；`validate_schema(fqn, &drafts.schema)` Ok（零 `ApiError`；若仍出 `IsIdentifier`，`verify_companions` 会因伴生名与声明名重名报错） | 新增 |
| `bootstrap真类型不误伤与冲突丢类型保op` | 新增 | 同元素再写 `pub struct Config;` → `$defs.Config` 为 `{"type":"object","description":""}` 且 `properties.Config` 为 `{"$ref":"#/$defs/Config"}`；冲突夹具 `pub fn walk_run` + `pub struct WalkRun` → 草稿只留 op `walk_run`（`WalkRun` 静默丢弃，零 `$defs` / 零镜像）；边界：`pub struct WalkRun` 换 `pub type WalkRun = u8;` / `pub enum WalkRun { A }` 同样被丢（丢类型保 op）；两份草稿均过写闸 | 新增 |
| `bootstrap伴生名过滤名单同源与不按后缀猜` | 边界 | 名单用 `naming::function_alias`（与写闸 `verify_companions` 同源）：`pub fn walk_run` 伴生 `WalkRun`；`pub fn new()`（构造器）不进名单 ⇒ `pub struct New;` 保留；`.i.rs` 内正牌类型（`pub struct LocalArchiCheck;` / `pub enum Mode { A }`）与 `pub struct CatalogProtocol;` / `pub struct AgentProviderProtocol;` / `pub struct WidgetProtocol;` / `pub struct WidgetConstructor;` 均保留在 `$defs`（不按 `.i.rs` / `Protocol` 后缀猜；`.i.rs` 内 `IsIdentifier` 被滤只因它是函数伴生名）；源码自证 `schema_draft` 体内用 `naming::function_alias` + `contract::is_constructor`，`fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String` 字面恰 1 处 | 新增 |
| `bootstrap草稿类型别名RHS投影（标量/容器）` | 新增 | 同元素 `pub type Count = u32;` → `{"type":"integer"}`；`pub type Names = Vec<String>;` → `{"type":"array","items":{"type":"string"}}`；`pub type Labels = BTreeMap<String, u8>;` → `{"type":"object","additionalProperties":{"type":"integer"}}`；`pub type Flag = bool;` → `{"type":"boolean"}`；`pub type Ratio = f64;` → `{"type":"number"}`；`pub type Text = &str;` → `{"type":"string"}`；每个类型 `properties` 带同名 `$ref` 镜像；整份草稿过 `validate_schema` | 新增 |
| `bootstrap草稿类型别名RHS投影（具名/元组/泛型壳）` | 新增 | 同元素 `pub type Wrap = Vec<Mode>;`（`Mode` 为 enum）→ `{"type":"array","items":{"$ref":"#/$defs/Mode"}}`；`pub type NodeKey = (String, u32, ChangeStepKind, u32);` → `{"x-common":{"note":"待剪枝：(String, u32, ChangeStepKind, u32)"}}`（`quote_like` Tuple 臂原文；题面 `…` 为缩写）；`pub type Pinned = Pin<Box<Mode>>;` → `{"x-common":{"note":"待剪枝：类型别名 → Pin"}}`；`pub type Shared = Arc<Mode>;` → note `待剪枝：类型别名 → Arc`（`Named` 条目不写 `type` 键）；整份草稿过写闸 | 新增 |
| `bootstrap草稿类型条目缺省回落与TS不入投影` | 边界 | `pub type Unit = ();` → `returns = Unknown("()")` 算缺省 → 原模板 `{"type":"object","description":""}`；`pub struct S;`（face `Both`）/ `pub enum E { A }`（kind `Enum`）/ `pub trait Tr {}`（kind `Trait`）→ 原模板；TS 元素 `export interface Foo { a: string }` / `export type Bar = string;`（`returns = Unknown("")`）→ 原模板；`Option` 折平：`pub type Maybe = Option<u32>;` → `{"type":"integer"}`、`Option<Vec<String>>` → array、`Option<Named>` → Named note；草稿过写闸 | 新增 |
| `bootstrap草稿throw写出` | 新增 | `pub fn run() -> Result<u32, String>` → `properties.run.x-function`：`returns = {"type":"integer"}`、`throw = {"type":"string"}`（与 `"async": true` 同款可选键）；`pub async fn fetch() -> Result<Vec<u8>, String>` → `returns` array + `throw` string + `"async": true` 三键并存；无 throw 的函数（`pub fn plain() -> u32`）→ `x-function` 无 `throw` 键；草稿过写闸 | 新增 |
| `bootstrap的outcome草稿原样过写闸` | 修改 | 夹具改写为 throw 两槽：`pub fn fetch() -> Result<String, String>` / `pub fn load_config() -> Result<Config, String>` / `pub struct Config;` → 草稿 `returns` 与 `throw` 均为粗投影、草稿全文 `"outcome"` 零命中；`validate_schema` Ok；反例：把某 `returns` 值改成 `{"x-common":{"note":"错误面"},"outcome":{"type":"string"}}` → `validate_schema` Err 点名 `outcome` 与值位允许集（表外键） | 修改 |
| `bootstrap草稿值位三种形态` | 修改 | `Result<Vec<u8>, String>`：`returns` 为 `{"type":"array","items":{"type":"integer"}}`、`throw` 为 `{"type":"string"}`；`Result<Config, String>`：`returns` 为 `{"$ref":"#/$defs/Config"}`、`throw` 为 string；`Option<Vec<String>>`：`returns` 为 array items string、无 `throw`；三份草稿全过写闸 | 修改 |
| `draft_function的throw与json_type无Outcome` | 修改 | `draft_function` 见 `symbol.throw` 在 `returns` 之后追加 `"throw": <json_type(throw)>`（与 `"async": true` 同款）；`json_type` 删 `Outcome` 臂（`include_str!("mod.rs")` 代码面 `ApiType::Outcome` 零命中）；`bootstrap` 响应形状零变化（`BootstrapDrafts { schema, doc }` 两键不变） | 修改 |
| `schema_draft签名与extract_element调用点锚` | 回归 | `fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String` 字面恰 1 处；`extract::extract_element(` 恰 2 处且逐字实参 `extract::extract_element(root, elements, element, &entry)` / `extract::extract_element(root, &elements, found, &entry)` 不变；`pub fn bootstrap(root: &Path, element: &str) -> Result<BootstrapDrafts, ApiError>` 不变 | 回归 |
| `bootstrap成员与双草稿既有面回归` | 回归 | 既有 `bootstrap不把成员起草成模块op` / `双草稿可直接落盘` / `bootstrap只出字符串` / `bootstrap元素面异常` / `bootstrap两态失败文案` / `bootstrap入口不在盘与元素面形态非法文案可判` / `结构诊断下render_all与bootstrap拒绝生成` 复跑 | 回归 |
| `common.json机制保留` | 边界 | `include_str!("common.json")` 仍在 `mod.rs`；`parse_common` / `meta.common` / `common_digest` / `protocol_value_keys` 派生机制保留（空表 → 空 Vec）；合成坏形态输入仍 `Err`；`common_type` 两侧 `fn common_type` 仍在 | 回归 |
| `schema_draft类型条目分派识别条件` | 边界 | 仅 `kind == Type ∧ face == Type ∧ returns 非缺省` 命中投影；`List` / `Map` 内层走值位 `json_type`（`$ref` 合法）；`Optional` 折平；`Named` / `Unknown(raw)` 条目不写 `type`；产出条目 ⊆ 条目层允许集（`validate_schema` Ok）；`properties` 镜像逐条在场 | 新增 |
| `verify_defs值位throw根三处点名` | 新增 | R1 `properties.run.x-function.throw: {"allOf":[]}` → `Err` pointer `properties.run.x-function.throw.allOf`；R2 `$defs.T.properties.cb.x-function.throw.allOf` → pointer 点名；R4 `$defs.T.x-static.open.x-function.throw.allOf` → pointer 点名；`throw` 内表外键（`pattern` / `result`）→ pointer 点名 `.throw`；嵌套 `throw.properties.inner.allOf` → pointer `…throw.properties.inner.allOf` | 新增 |
| `verify_defs值位throw合法形态放行` | 正向 | 模块 op / `$defs` 方法 / `x-static` 方法写 `throw: {"type":"string"}` / `{"$ref":"#/$defs/E"}` / `{"type":["string","null"]}` / 值位内联 object → 全 `Ok`；`x-function` 内层 `params[].name` / `async` / `owner` / `description` / `mutates` 与 `throw` 共存不被判未知键（值位根是枚举而非纯递归） | 新增 |
| `verify_defs值位throw不是值位允许键` | 异常 | 值位对象里写 `throw`（数据字段 `$defs.T.properties.f = {"type":"object","throw":{"type":"string"}}`、参数 `params[0].schema.throw`、`returns.throw`）→ 表外键 `ApiError`，pointer 点名 `.throw` 与值位允许集；`x-constructor.x-function.params[0].schema.throw` 同样表外键；`throw` 不是协议键（`protocol_value_keys()` 为空） | 新增 |
| `verify_class_members构造器禁throw` | 新增 | `x-constructor.x-function` 带 `"throw": {"type":"string"}` → `ApiError` 点名 `throw` 与「构造没有错误通道」/出路（指向 `x-static`）；对照 `x-static.open.x-function.throw` 合法 `Ok`；既有 `returns` / `async: true` 负例（`verify_class_members构造器形态负例`）复跑 | 新增 |
| `verify_defs值位七根与四个下行口` | 修改 | 既有 8 例（R1 op returns/param、R2 数据字段/函数指针 returns、R3 constructor param、R4 static returns、R5 union 分支、三层嵌套）复跑；补 R6 `$defs.T.items.allOf` → `$defs.T.items.allOf`；R7 `$defs.T.additionalProperties.pattern` → pointer；补 `.throw` 三根（与 `verify_defs值位throw根三处点名` 互证）；`verify_defs值位四个下行口`（`properties` / `items` / `additionalProperties` / `anyOf[0]`）复跑 | 修改 |
| `verify_defs值位映射键派生自规则表` | 修改 | `meta().common.is_empty()` 且 `protocol_value_keys() == []`；值位 `{"x-common":{"note":"仅注记"}}` 通过；值位 `{"x-common":{"note":"错误面"},"outcome":{"type":"string"}}` → `ApiError` 点名 `outcome` 与值位允许集（表外键）；`{"x-common":{"note":"错误面"},"result":{"type":"string"}}` 同样 `Err`；派生机制保留（源码自证 `protocol_value_keys` 读 `meta().common`、`protocol_key` 换算单点） | 修改 |
| `validate_schema的outcome表外键` | 新增 | 整份 schema 走 `validate_schema`：`properties.fetch.x-function.returns = {"x-common":{"note":"错误面"},"outcome":{"type":"string"}}` → `Err(ApiError::Contract)` 点名 pointer 与允许集；字段值位含 `outcome` → 同拒；`{"x-common":{"note":"仅注记"}}` 通过；`protocol_value_keys()` 归零 | 新增 |
| `validate_schema的throw整链过闸` | 正向 | 含模块 op `throw` / `$defs` 方法 `throw` / `x-static` `throw` 的完整 schema → `validate_schema` `Ok`；`x-constructor` 带 `throw` → `Err`；`throw` 值位非法形态 → `Err` pointer；`pub fn validate_schema(fqn: &str, text: &str) -> Result<Contract, ApiError>` 签名/闸数九道源码锚复跑 | 新增 |
| `validate_schema存量语料零回归` | 修改 | 红期：模型目录 8 份含 `outcome` 的 schema（`Archi` / `Shell` / `Checks` / `Workflow` / `AgentRuntime` / `Exec` / `VcsRuntime` / `Watch`）逐份 `ApiError`（`outcome` 表外键）；corpus 语料（无 `outcome`）仍 `Ok`；红期接受（Q8 / DD14）——**不得以改数据 / 加 `ignore` / 删断言消红**；`load_contracts` 停摆、`archi check` 门禁 `CheckError::Config` 属预期（`## 不可测试项 2`） | 修改 |
| `verify_defs字段键集与适用性零改动` | 回归 | 既有条目层键集 / 条目 type 值域 / G1–G4 / 结构键适用性 / `$ref` 兄弟键与本地别名拒 / 嵌套 `$defs` / `x-class` 骨架 / class key positions / degraded 词表 / 值位 R6R7 与嵌套 pointer 断言复跑（零改动判据） | 回归 |
| `validate_schema与verify_defs同源` | 回归 | `validate_schema` 与 `verify_defs` 逐字同文案 / 写闸与装载期同源 / `validate_schema` 空壳规模与分工 既有断言复跑 | 回归 |
| `schema源码doc值位根随动` | 边界 | 源码自证 `include_str!("schema.rs")`：`visit_function_value_roots` doc 写 params / returns / throw；`protocol_value_keys` / `value_allowlist` doc 说明规则表置空后零键、`outcome` 不再合法；`fn visit_function_value_roots(` 仍私有恰 1 处；`verify_class_members` doc 禁项列 `throw` | 新增 |
| `render的outcome为result（改写为throw两槽）` | 修改 | 原 `render的outcome为result` 改写：op `{"params":[{"name":"path","schema":{"type":"string"}}],"returns":{"type":"integer"},"throw":{"type":"string"}}` → 含 `const _: Load = super::load;` 与 `fn(&str) -> Result<i64, String>`；不生成 `pub struct Outcome`；无 `throw` 的 op 仍 `-> i64` 原形 | 修改 |
| `render的throw两槽三处` | 新增 | 三处拼装点：`op_function_type`（module op）→ `fn(&str) -> Result<i64, String>`；`method_signature`（`$defs.T` x-class 实例方法 / `x-static`）→ `fn m(&self, …) -> Result<T, E>` / `(params) -> Result<T, E>`；`function_pointer`（`$defs.T.properties.cb` x-function）→ `pub cb: fn(…) -> Result<T, E>,`；`E` 经 `value_type(throw, Position::Return, common)` | 新增 |
| `render的throw缺省返回兜底` | 边界 | 仅 `throw`（无 `returns`）的 module op → `Result<(), String>`；仅 `throw` 的 `method_signature` 不折叠 `(params)` 早退分支 → `(params) -> Result<(), String>`；仅 `throw` 的 `function_pointer` → `fn(params) -> Result<(), String>`；`E` 为容器 / `$ref` / nullable（`{"type":"array","items":{"type":"string"}}` → `Vec<String>`、`{"$ref":"#/$defs/Err"}` → `Err`、`{"type":["string","null"]}` → `Option<String>`） | 新增 |
| `common_type空表回落普通分派` | 修改 | `meta.common` 空表（产品态）渲染 `returns` / `throw` 普通 schema → 走普通 type 分派（`String` / `i64` / `Result<i64, String>`），不 panic、零空洞包装；`common_type` 查表位仍在（`source.contains("fn common_type")`）；空表恒 `None` | 修改 |
| `common_type按表展开且随表变化` | 修改 | 注入自定义非空规则表（`Outcome` → `Mapped<{}>`）后渲染 `throw` 两槽 → 产物仍为原生硬编码 `Result<T, E>`（不随表变；两槽模板不经 `common.json`）；`common_type` 仍从 `meta.common` 派生，产品空表恒 `None` | 修改 |
| `渲染器产品面零硬编码映射串` | 修改 | 改写为源码自证：`emit/rust.rs` 代码面含原生两槽 `Result<` 拼装（`op_function_type` / `method_signature`）；零 `Outcome` / `result<` / 旧模板串 `Result<{}, String>`；`common_type` 查表单点在案；`value_type` / `eq_able` doc 去 `Outcome` 指称 | 修改 |
| `render的facet保守不推eq` | 修改 | `映射规则字段（Outcome）` 夹具改写（以无 `type` 的表外键字段 / 自定义规则说明空表 `common_type` 恒 `None` ⇒ `eq_able` 仍保守 `false`）；`number` / `x-function` / `$ref 不可解析` 三例复跑；doc 去 Outcome 指称 | 修改 |
| `Outcome直接渲染夹具改写（rust）` | 修改 | 既有把 `{"outcome": …}` 作值位 / union 分支的直接渲染夹具（`render的oneof三类分支均带负载` 的「协议键」例、`render的oneof兜底与负载分支零回归` 的第三分支）改写为非 outcome 形态（`$ref` / nullable / 容器分支或移除），断言随动；产品源码零 `Outcome` | 修改 |
| `render两槽回归与既有平面` | 回归 | 既有 Rust 渲染断言复跑（容器位置分派 / 可选可空两轴 / 自动构造器 / 见证行 / 透传 / 枚举 / 类 trait / derive facet 环容忍）；`value_type` / `param_list` / `render` 签名零改动 | 回归 |
| `render的可选参数与outcome信封（改写为throw两槽）` | 修改 | 原 `render的可选参数与outcome信封` 改写：optional 参数 `a: string \| null` 断言保留；`{"params":[],"returns":{"type":"string"},"throw":{"type":"string"}}` → `export type Load = () => { ok: string } \| { err: string };`；仅 `throw`（无 `returns`）→ `{ ok: void } \| { err: string }`；`async: true` + `throw` → `Promise<{ ok: string } \| { err: string }>`（既有 async 外层规则保持） | 修改 |
| `render的throw两处` | 新增 | `return_text`（module op / `x-static`）与 `function_type`（interface 成员 / 函数指针字段）均读 `throw` → `{ ok: T } \| { err: E }`；E 经 `value_type(throw, Position::Return, scope)`（`$ref` / `string[]` / `string \| null` 各一）；`function_type` 不做第二份拼装（经 `return_text`）；class 方法 `m: () => { ok: T } \| { err: E };`；`x-static` 成员 `load (): { ok: T } \| { err: E };` | 新增 |
| `render的throw缺省返回` | 边界 | 仅 `throw`（无 `returns`）的 op / method / `x-static` → `{ ok: void } \| { err: E }`；`throw` 为 array / `$ref` / nullable 时 `E` 文本逐项正确；`async: true` + `throw` 仅缺省返回 → `Promise<{ ok: void } \| { err: E }>` | 新增 |
| `render的映射规则先于nullable（outcome边界改写）` | 修改 | 原 `{"outcome": …, "type": "null"}` 映射规则先于 nullable 夹具改写（`outcome` 已退役，映射规则表空）；保留 `$ref` 先于 nullable 断言；nullable 与 union 分支仍在值位正确展开；函数返回位的 throw 两槽形态不受 nullable 判序影响 | 修改 |
| `render的数组元素位映射规则与嵌套` | 修改 | 原 `items: {"outcome": …}` 夹具改写为 `items: {"type":["string","null"]}` / 嵌套数组 / `$ref`（或移除映射规则分支）；嵌套括号断言保留；零 `outcome` 引用 | 修改 |
| `common_type空表回落普通分派` | 修改 | meta.common 空表渲染普通 op / 字段 → 普通 type 分派（`Record<string, unknown>` 一类兜底、`$ref` 直出）；`throw` 两槽由原生硬编码产生；不 panic；`common_type` 单点在案 | 修改 |
| `common_type按表展开且随表变化` | 修改 | 注入自定义规则表后渲染 `throw` → 产物仍 `{ ok: T } \| { err: E }`（不随表变；模板原生硬编码）；`common_type` 保留且空表恒 `None` | 修改 |
| `渲染器产品面零硬编码映射串` | 修改 | 改写为源码自证：`emit/ts.rs` 代码面含原生两槽 `{ ok:` / `{ err:` 拼装（`return_text` 单点）；零 `Outcome` / 旧模板串 `{ ok: {} } \| { err: string }`；`function_type` 经 `return_text`；`common_type` 查表单点在案 | 修改 |
| `render值声明不套整签名包装` | 修改 | interface 成员位 `throw` → `load: () => { ok: string } \| { err: string };`；`x-static` 值声明位（`return_text` 直出）→ `load (): { ok: string } \| { err: string };`（不再用 `outcome`）；`common_type(function, …)` 整签名包装空转不影响 | 修改 |
| `TS渲染既有面回归` | 回归 | 既有 TS 渲染断言复跑（可选 / 可空 / 数组元素位 / 联合 / 类与构造器 / 隐式构造 / 金样演练 / specifier / `x-function` 不变量）；源码零 `Outcome` | 回归 |
| `契约同源throw与ApiSymbol字段` | 新增 | 读 `Archi.schema.json`：`$defs.ApiType.oneOf` 恰 10 支（Str/OwnedString/Int/Float/Bool/List/Map/Optional/Named/Unknown，无 `Outcome`）；`ApiSymbol.properties.throw == {"anyOf":[{"$ref":"#/$defs/ApiType"},{"type":"null"}], "description": <DD16 ⑤ 逐字>}`；`required` 含 `throw`（11 项）；`properties` 键序 `throw` 紧跟 `returns`；`returns` description = DD16 ④；`ApiSymbolKind` Type description = DD16 ①；`SymbolFace` description 含 `trait / type 别名 Type`（DD16 ②）；`CommonRule` description = DD16 ③。`lib.i.rs` 副本含 `pub throw: Option<ApiType>`、`ApiType` 10 变体（无 `Outcome`）、`ApiSymbol` / `ExportSurface` / `TypeDecl` 无 `Eq` derive（Q3 预期）；`lib.i.rs` doc 与 schema description 同文 | 新增 |
| `源码doc与schema描述同文` | 新增 | `api/extract/mod.rs` 的 `ApiSymbolKind::Type` / `SymbolFace` / `ApiSymbol.returns` / `ApiSymbol.throw` doc 与 `api/mod.rs` 的 `CommonRule` doc：按既有 join 规则（每行去 `/// ` 前缀、去空行后以单空格连接）与 schema description 逐字相等（DD16 附 ①–⑤）；`SymbolFace` 的 TS 句与其余行逐字不动；`ApiSymbolKind` 其余分支 doc 不动 | 新增 |
| `crate根出口面零随动` | 回归 | `lib.rs` 含 `pub mod api;`、`pub use api::contract::is_identifier;`、`pub use api::schema::validate_schema;` 等既有出口；`#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;` 接线在案（编译闭合）；`crate::is_identifier` / `crate::is_fqn` 根导出可用（既有 `契约op回归` / `is_identifier形态越界` / `is_fqn形态越界` 复跑） | 回归 |
| `ContractOp签名透传throw` | 新增 | `Contract::from_schema` 解包 `x-function`：带 `throw` 的 op → `ContractOp.signature["throw"]` 原样保留、`description` 仍被丢弃；无 `throw` 的 op 无该键；`signature_of` 可消费（短形 `result<T, E>`）；`verify_companions` 等零改动 | 新增 |
| `契约装载与verify_companions回归` | 回归 | 既有契约装载断言与 `verify_companions不把op_reexport键当已声明类型名` / 伴生名碰撞断言复跑（零改动） | 回归 |
| `is_rust_keyword不含throw` | 新增 | `is_rust_keyword("throw") == false`；`field_ident("throw") == "throw"`（无需 `r#`）；`RUST_KEYWORDS` 51 项不变；`throw` 与既有 RUST 关键字无交集 | 新增 |
| `is_fqn()` | 回归 | 接口面行为复跑：非空、不含路径分隔符与盘符前缀、无空段；`App.Core.Archi` true；`""` / `.App` / `App..X` / `a/b` / `C:App` false；既有 `paths_test` 断言复跑 | 回归 |
| `is_identifier()` | 回归 | 接口面行为复跑：`[A-Za-z_][A-Za-z0-9_]*` 全串匹配；`abc` / `_x1` true；`""` / `1a` / `a-b` / 非 ASCII false；`properties` / `$defs` 键、操作名、参数名、`owner`、`$ref` 末段名共用实现（既有 `contract_test` 断言复跑） | 回归 |
| `resolve()` | 回归 | 接口面行为复跑：文件 / 目录 / 元素归属与 `matched` / `via`；空模型合法（`gaps.unowned`）；三组坐标全空拒绝；`includeFiles` 才读源文件清单；超上限 `coverage.truncated`；区域四类（`containing` 永不进 `matches`）；既有 `resolve_test` 断言复跑 | 回归 |
| `edge_facts()` | 回归 | 接口面行为复跑：`declared` 可空 + `used` + 两桶求差 + `occurrences` + `scannedFiles`；未声明元素对可查；起点不存在拒绝；与 `trace_edge` 同一份对账（既有 `relation_test` 断言复跑） | 回归 |
| `trace_expand()` | 回归 | 接口面行为复跑：depth 1..3（0 / 4 拒绝）；BFS 层序 / 同层 FQN 序 / 边端点序；截断留痕且 `counts` 真值（既有 `trace_test` 断言复跑） | 回归 |
| `trace_path()` | 回归 | 接口面行为复跑：有链确定性单链；无链 `found = false` 合法报告；起终点不存在拒绝；`direction` 只收 `in` / `out`（`both` 拒绝）（既有 `trace_test` 断言复跑） | 回归 |
| `trace_subtree()` | 回归 | 接口面行为复跑：节点 = 自身 + 严格 FQN 前缀后代（FQN 序）；`counts` 真值；根不存在拒绝（既有 `trace_test` 断言复跑） | 回归 |
| `trace_edge()` | 回归 | 接口面行为复跑：元素对入口；`declared = null` 缺席不是错误；起点不存在拒绝；与 `edge_facts` 同源（既有 `trace_test` 断言复跑） | 回归 |
| `load_config()` | 回归 | 接口面行为复跑：文件缺失即空配置；两键 `ignore` / `exclude`；锚点二选一 / `checks` 必填非空 21 值 / arity / `reason` / FQN 校验 / 未知键拒绝；第 N 条定位（既有 `drift/config_test` 断言复跑） | 回归 |
| `apiUndeclared判据面零改动` | 回归 | 既有 `check_test` 断言复跑：`External ∧ kind ≠ Function ∧ !type_only` − `$defs` 键集 / 伴生名豁免；`apiUndeclared` 名字去重与 `type_only` 排除；`severity()` / `category` 八值 / 首错序逐字不变；本文件零改动（spec Module Contract） | 回归 |
| `apiMissing与判据词汇零改动` | 回归 | 既有 `apiMissing` 正反例与 `ArchiApiFindingKind` 十一值 / `ApiFindingSeverity` 二值 / `REPORT_VERSION` 回归；`check.rs` 零改动 | 回归 |
| `语料emit金样摘要重录` | 修改 | `tests/corpus/emit/**` 10 份 `.golden`（`class-inline` / `internal-defs` / `named-containers` 各 2 + `nested-ref` / `nested-ref-ts` 各 2）的头注释 `common.json@sha256:<12 位>` 摘要行随 `common.json` 置空重录（`DESKTOP_GOLDEN_REWRITE=1`）；其余行逐字节零 diff（语料无 outcome，渲染零其它变化）；人工确认 diff 只在摘要行；MUST NOT 手改 | 修改 |
| `golden登记与语料零回归` | 回归 | 语料 case 登记完整（无缺失 / 多余）；既有 `tests/golden_test.rs` 判定面断言复跑；drift 金样不受影响（无 `commonDigest`）；重录判定仍按登记面执行 | 回归 |
| `ApiType` | 修改 | 删 `Outcome(Box<ApiType>)` 变体（11 → 10）；`render` 删 `result<…>` 臂；`schema_type` 删 `outcome` 分支；契约 `$defs.ApiType.oneOf` 10 支无 `Outcome`；短形 `result<…>` 不再由 `render` 产出；源码/测试零 `ApiType::Outcome` 残留 | 修改 |
| `ApiSymbol` | 修改 | 新增 `pub throw: Option<ApiType>`（`returns` 之后，doc 取 DD16 ⑤）；`returns` doc 改口径（DD16 ④）；字段面 12 项（11 required + 可选 `owner`）与契约一致；全部 `ApiSymbol { … }` 字面量（产品 `rust.rs` 2 + `ts.rs` 3；测试 3 处：`api/extract/mod_test.rs` 1 + `api/check_test.rs` 2）同批补字段；不进 DTO / specta（bindings 零 diff） | 修改 |
| `ApiSymbolKind` | 修改 | 仅描述：`Type` 分支 description = `类型（\`struct\` / \`interface\` / \`class\` / \`type\`）`（DD16 ①）；四值封闭（`Type` / `Trait` / `Enum` / `Function`）不变；源码 doc 与 schema 同文；`kind` 是声明形态、不再与 `face` 单射 | 修改 |
| `SymbolFace` | 修改 | 仅描述：Rust 判定句补「trait / type 别名 `Type`」（DD16 ②），TS 句与其余行逐字不动；三值封闭（`Type` / `Value` / `Both`）不变；`push_type` 显式给 face（struct / enum `Both`、trait / type `Type`）；`type_only()` / `union()` 行为不变 | 修改 |
| `CommonRule` | 修改 | 仅描述：去 `Outcome` 指称，说明规则表本期置空（`{}`；机制与查表位保留）（DD16 ③）；形状（`rust` / `typescript` required；`degraded` / `note` 可选）不变；`common.json` 置空后 `meta.common` 为空表 | 修改 |
| `ResolveInput` | 回归 | 接口面行为零改动：字段 files/dirs/elements/includeFiles（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveReport` | 回归 | 接口面行为零改动：字段 model/coverage/matches/elements/assetFiles/gaps/region（required 7 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveModel` | 回归 | 接口面行为零改动：字段 elements/withPath/relations（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveCoverage` | 回归 | 接口面行为零改动：字段 files/owned/unowned/excluded/elements/truncated（required 6 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveMatch` | 回归 | 接口面行为零改动：字段 file/element/via/matched/exists/source/excluded/containsElements（required 8 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveElement` | 回归 | 接口面行为零改动：字段 fqn/kind/summary/modelFile/modelLine/path/entry/children/descendants/assets/gaps/neighbors/files（required 13 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveEntry` | 回归 | 接口面行为零改动：字段 path/absence/problem（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveAssets` | 回归 | 接口面行为零改动：字段 applicable/doc/schema/generated（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveAsset` | 回归 | 接口面行为零改动：字段 path/present（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveAssetFiles` | 回归 | 接口面行为零改动：字段 model/doc/schema/generated（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveAssetFile` | 回归 | 接口面行为零改动：字段 element/path/present（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveGaps` | 回归 | 接口面行为零改动：字段 unowned/paths/entries/docs/schemas/generated（required 6 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveNeighbors` | 回归 | 接口面行为零改动：字段 dependsOn/dependedBy/truncated（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveNeighbor` | 回归 | 接口面行为零改动：字段 target/description（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ResolveRegion` | 回归 | 接口面行为零改动：字段 query/equal/inside/partial/containing/truncated（required 6 项）与形状契约保持；既有断言复跑 | 回归 |
| `RegionEntry` | 回归 | 接口面行为零改动：字段 fqn/paths/children（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `RegionPartial` | 回归 | 接口面行为零改动：字段 fqn/insidePaths/outsidePaths（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ExpandRequest` | 回归 | 接口面行为零改动：字段 element/direction/depth（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `PathRequest` | 回归 | 接口面行为零改动：字段 from/to/direction（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `SubtreeRequest` | 回归 | 接口面行为零改动：字段 element（required 1 项）与形状契约保持；既有断言复跑 | 回归 |
| `EdgeRequest` | 回归 | 接口面行为零改动：字段 from/to（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `TraceNode` | 回归 | 接口面行为零改动：字段 fqn/kind/summary/path/distance（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `TopologyEdge` | 回归 | 接口面行为零改动：字段 from/to/description/apis/types（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `FrontierNode` | 回归 | 接口面行为零改动：字段 fqn/out/in（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `TraceCounts` | 回归 | 接口面行为零改动：字段 nodes/edges/frontier（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ExpandReport` | 回归 | 接口面行为零改动：字段 root/direction/depth/nodes/edges/frontier/counts/truncated（required 8 项）与形状契约保持；既有断言复跑 | 回归 |
| `PathReport` | 回归 | 接口面行为零改动：字段 from/to/direction/found/nodes/edges/counts（required 7 项）与形状契约保持；既有断言复跑 | 回归 |
| `SubtreeEdges` | 回归 | 接口面行为零改动：字段 internal/incoming/outgoing（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `SubtreeCounts` | 回归 | 接口面行为零改动：字段 internal/incoming/outgoing（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `SubtreeReport` | 回归 | 接口面行为零改动：字段 element/nodes/edges/counts/truncated（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `EdgeReport` | 回归 | 接口面行为零改动：字段 from/to/declared/used/usedNotDeclared/declaredNotUsed/nameBlind/occurrences/scannedFiles（required 9 项）与形状契约保持；既有断言复跑 | 回归 |
| `TraceOccurrence` | 回归 | 接口面行为零改动：字段 file/line/specifier/typeOnly（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `PairFacts` | 回归 | 接口面行为零改动：字段 declared/used/usedNotDeclared/declaredNotUsed/nameBlind/occurrences/scannedFiles（required 7 项）与形状契约保持；既有断言复跑 | 回归 |
| `PairDeclared` | 回归 | 接口面行为零改动：字段 description/apis/types/modelFile/modelLine（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `TraceDirection` | 回归 | 接口面行为零改动：封闭词表 in / out / both 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `ArchiDriftKind` | 回归 | 接口面行为零改动：封闭词表 undeclaredDependency / pathNotFound / noPath / undeclaredApi / unfulfilledDeclaration / unusedDeclaration / siblingOverlap / ancestorContainment / apiWithoutPath / globImport 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `CheckConfig` | 回归 | 接口面行为零改动：字段 ignore/exclude（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `IgnoreRule` | 回归 | 接口面行为零改动：字段 element/from/to/checks/reason（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiDriftSuppressedEntry` | 回归 | 接口面行为零改动：字段 kind/element/from/to/reason（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `Ancestor` | 回归 | 接口面行为零改动：字段 namespace/name（required 1 项）与形状契约保持；既有断言复跑 | 回归 |
| `ApiCheckInput` | 回归 | 接口面行为零改动：字段 root/elements/relations/contracts/schemas/symbols/doc_present/facts（required 8 项）与形状契约保持；既有断言复跑 | 回归 |
| `ApiError` | 回归 | 接口面行为零改动：封闭词表 Io / Contract / Element / Syntax 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `ApiFindingSeverity` | 回归 | 接口面行为零改动：封闭词表 Warn / Error 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `ApiMeta` | 回归 | 接口面行为零改动：字段 tool_version/common_digest/schema_uri/common（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `ApiParam` | 回归 | 接口面行为零改动：字段 name/ty/optional（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ApiSnapshot` | 回归 | 接口面行为零改动：字段 contracts/schemas/symbols/doc_present（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `ApiStatus` | 回归 | 接口面行为零改动：封闭词表 declared / none 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `ArchiApiCheck` | 回归 | 接口面行为零改动：字段 meta/mismatched/orphaned/missing（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiApiFinding` | 回归 | 接口面行为零改动：字段 kind/category/element/target/message/occurrences/tier（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiApiFindingKind` | 回归 | 接口面行为零改动：封闭词表 apiEntryMissing / apiMissing / apiUndeclared / apiUnexpected / apiShadowing / apiRefMissing / apiNestedCrossCrate / apiConstructorDeclared / apiRelationMismatch / docMissing / schemaMissing 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `ArchiApiMeta` | 回归 | 接口面行为零改动：字段 toolVersion/commonDigest（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiApiRef` | 回归 | 接口面行为零改动：字段 status/contractPath/schemaPath/generatedPath（required 1 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiApiWriteOutcome` | 回归 | 接口面行为零改动：字段 written/unchanged（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiAssetSet` | 回归 | 接口面行为零改动：字段 topology/interface/doc（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiChangeSummary` | 回归 | 接口面行为零改动：字段 elementsAdded/elementsRemoved/relationsAdded/relationsRemoved/diagnostics（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiCheckStatus` | 回归 | 接口面行为零改动：封闭词表 clean / errors / warnings / noChanges / skipped 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `ArchiDependedBy` | 回归 | 接口面行为零改动：字段 source/description（required 1 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiDependsOn` | 回归 | 接口面行为零改动：字段 target/description（required 1 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiDiagnostic` | 回归 | 接口面行为零改动：字段 kind/message/file/line/column（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiDiagnosticKind` | 回归 | 接口面行为零改动：封闭词表 syntaxError / missingField / invalidValue / unknownField / duplicateElement / cycle / dependsOnAncestor / unknownReference / orphanHierarchy / entryOutsidePath / duplicatePath 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `DiagnosticKind` | 回归 | 接口面行为零改动：结构诊断种类（进程内名）：`pub use ArchiDiagnosticKind as DiagnosticKind…；既有断言复跑 | 回归 |
| `ArchiDocAsset` | 回归 | 接口面行为零改动：字段 path/present/bytes/lines/headings（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiDriftEntry` | 回归 | 接口面行为零改动：字段 kind/from/to/message/occurrences（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiDriftModel` | 回归 | 接口面行为零改动：字段 elements/relations/structuralErrors/warnings（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiDriftOccurrence` | 回归 | 接口面行为零改动：字段 file/line/specifier/typeOnly（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiDriftReport` | 回归 | 接口面行为零改动：字段 version/timestamp/root/change/modelHash/model/scan/errors/warnings/suppressed/apiFindings/status（required 11 项）与形状契约保持；既有断言复跑 | 回归 |
| `Report` | 回归 | 接口面行为零改动：架构漂移报告（`drift` 模块的短名出口）：`pub use ArchiDriftReport as Report…；既有断言复跑 | 回归 |
| `ArchiElement` | 回归 | 接口面行为零改动：字段 fqn/kind/path/summary/metadata/modelFile/modelLine/mark/api/entry/doc（required 8 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiElementBrief` | 回归 | 接口面行为零改动：字段 fqn/kind/api/summary/hasPath（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiExcludedFile` | 回归 | 接口面行为零改动：字段 file/rule（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiFileEntry` | 回归 | 接口面行为零改动：字段 path/name/kind/mark/owners/contains/exists（required 7 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiFileTree` | 回归 | 接口面行为零改动：字段 entries（required 1 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiGraph` | 回归 | 接口面行为零改动：字段 elements/relations/diagnostics（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiInterfaceAsset` | 回归 | 接口面行为零改动：字段 path/present/bytes/ops/classes/types/reexports/categories/abstract/reexportedAs（required 9 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiReexportAlias` | 回归 | 接口面行为零改动：字段 name/element/alias（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiMatchedElement` | 回归 | 接口面行为零改动：字段 element/files（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiModuleDetail` | 回归 | 接口面行为零改动：字段 element/dependsOn/dependedBy/children/doc/api/resolvedEntry/fileHash/assets/reading（required 9 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiModulePage` | 回归 | 接口面行为零改动：字段 detail/slice/rollup（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiModuleSlice` | 回归 | 接口面行为零改动：字段 elements/relations（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiModuleRollup` | 回归 | 接口面行为零改动：字段 outgoing/incoming（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiRollupGroup` | 回归 | 接口面行为零改动：字段 target/description/apis/types/edges（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiRollupEdge` | 回归 | 接口面行为零改动：字段 from/to（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiRelation` | 回归 | 接口面行为零改动：字段 from/to/description/mark/reason/apis/types（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiResolvedEntry` | 回归 | 接口面行为零改动：字段 path/absence/problem（required 0 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiScanReport` | 回归 | 接口面行为零改动：字段 scannedFiles/excluded/unmatchedFiles/matched/unresolved（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiSearchResult` | 回归 | 接口面行为零改动：字段 elements/doc（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiTopologyAsset` | 回归 | 接口面行为零改动：字段 file/line/out/in（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArchiUnresolvedFile` | 回归 | 接口面行为零改动：字段 file/specifier/message（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArtifactDiff` | 回归 | 接口面行为零改动：字段 mismatched/orphaned/missing（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ArtifactWriter` | 回归 | 接口面行为零改动：生成物写盘端口（**纯类型**：本 crate 仍零写盘、零 spawn、零 IO；既有断言复跑 | 回归 |
| `BootstrapDrafts` | 回归 | 接口面行为零改动：字段 schema/doc（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `CheckError` | 回归 | 接口面行为零改动：封闭词表 Stopped / Config / Scan / Syntax 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `CheckInput` | 回归 | 接口面行为零改动：字段 root/change/cancel（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ConfigError` | 回归 | 接口面行为零改动：封闭词表 Syntax / Invalid 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `Contract` | 回归 | 接口面行为零改动：字段 fqn/title/file/ops/classes/public_surface/public_classes/types/reexports/op_reexports（required 10 项）与形状契约保持；既有断言复跑 | 回归 |
| `ContractOp` | 回归 | 接口面行为零改动：字段 id/line/signature/reexport（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `DeleteSet` | 回归 | 接口面行为零改动：字段 elements/relations（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `DependencyEdge` | 回归 | 接口面行为零改动：字段 from/to/file/line/specifier/type_only/names/type_names/name_blind/reexport（required 10 项）与形状契约保持；既有断言复跑 | 回归 |
| `Diagnostic` | 回归 | 接口面行为零改动：字段 kind/message/file/line/column（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `EdgeMark` | 回归 | 接口面行为零改动：封闭词表 none / unfulfilled / crossKind / exempt 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `EditError` | 回归 | 接口面行为零改动：字段 kind/facts（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `EditErrorKind` | 回归 | 接口面行为零改动：封闭词表 ModelHasDiagnostics / ElementNotFound / ElementNotTable / ParentMissing / RelationEndpointMissing / TargetInvalid / ElementKindMissing / ElementAlreadyExists / FqnInvalid / SourceReadFailed / SourceParseFailed / ElementTableMissing / ExpectMismatch / DeleteHasChildren / DeleteHasRelations / RelationNotFound / RelationDuplicated / RelationDeleteHasFields / RelationDuplicateInBatch / CascadeCrossFile / RelationOwnedElsewhere / RenderSelfCheck / ReadBackMismatch 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `EditWarning` | 回归 | 接口面行为零改动：字段 kind/severity/message（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `Element` | 回归 | 接口面行为零改动：字段 fqn/kind/api/entry/path/doc/summary/metadata/file/line（required 7 项）与形状契约保持；既有断言复跑 | 回归 |
| `ElementFacts` | 回归 | 接口面行为零改动：一次判定所需的元素级事实（构建后只读）；既有断言复跑 | 回归 |
| `ElementKind` | 回归 | 接口面行为零改动：封闭词表 package / module / composite 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `ElementSpec` | 回归 | 接口面行为零改动：字段 fqn/kind/api/entry/path/doc/summary/metadata/relations/file/create/expect（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `EmitTarget` | 回归 | 接口面行为零改动：字段 kind/form/is_public/modules（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `EntryAbsence` | 回归 | 接口面行为零改动：封闭词表 undeclared / disabled 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `EntryForm` | 回归 | 接口面行为零改动：封闭词表 Crate / SubdirModule / SingleFile 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `EntryProblem` | 回归 | 接口面行为零改动：封闭词表 Malformed / NotOnDisk 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `EntryState` | 回归 | 接口面行为零改动：封闭词表 Resolved / Invalid / Absent 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `ExcludeSet` | 回归 | 接口面行为零改动：编译一次复用的排除矩阵：默认规则在前、配置追加在后（**追加不替换**）；既有断言复跑 | 回归 |
| `ExportKind` | 回归 | 接口面行为零改动：封闭词表 Class / Function / Type 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `ExportSurface` | 回归 | 接口面行为零改动：字段 symbols/named/star/declarations/imports/default_declaration（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `FileEntryKind` | 回归 | 接口面行为零改动：封闭词表 dir / file 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `FileTreeMark` | 回归 | 接口面行为零改动：封闭词表 elementRoot / member / containsElements / none 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `FixScope` | 回归 | 接口面行为零改动：封闭词表 ElementExists / Kind / Hierarchy / Relation / RelationApis / Path / Entry / Schema / Doc 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `FixTarget` | 回归 | 接口面行为零改动：封闭词表 Topology / Registry 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `GeneratedFile` | 回归 | 接口面行为零改动：字段 path/content（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `GeneratedKind` | 回归 | 接口面行为零改动：封闭词表 Rust / TypeScript 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `ImportBinding` | 回归 | 接口面行为零改动：字段 imported/namespace/specifier（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ImportFact` | 回归 | 接口面行为零改动：字段 specifier/line/type_only/names/type_names/name_blind/reexport（required 7 项）与形状契约保持；既有断言复跑 | 回归 |
| `Language` | 回归 | 接口面行为零改动：封闭词表 Rust / TypeScript / Unknown 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `Model` | 回归 | 接口面行为零改动：字段 elements/relations（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `ModelDiff` | 回归 | 接口面行为零改动：字段 elements_added/elements_removed/relations_added/relations_removed（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `ModelGraph` | 回归 | 接口面行为零改动：内存架构图（唯一构建点产物；非 `Clone`——单点持有语义）；既有断言复跑 | 回归 |
| `ModelWrite` | 回归 | 接口面行为零改动：字段 file/content/hash（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `ModuleRef` | 回归 | 接口面行为零改动：字段 module_path/ts_specifier/is_public（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `NamedExport` | 回归 | 接口面行为零改动：字段 local/exported/specifier/type_only（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `Neighborhood` | 回归 | 接口面行为零改动：字段 depends_on/depended_by/children（required 3 项）与形状契约保持；既有断言复跑 | 回归 |
| `NodeMark` | 回归 | 接口面行为零改动：封闭词表 none / unfulfilled 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `OpReexport` | 回归 | 接口面行为零改动：字段 target_fqn/op（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `Owner` | 回归 | 接口面行为零改动：封闭词表 Element / None 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `OwnerIndex` | 回归 | 接口面行为零改动：归属索引（构建一次复用）：归一后的 `(元素 FQN, 前缀)` 条目表 + 生成物入口索引；既有断言复跑 | 回归 |
| `ParseOutcome` | 回归 | 接口面行为零改动：字段 model/diagnostics（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `Position` | 回归 | 接口面行为零改动：封闭词表 Param / Return / Field 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `Relation` | 回归 | 接口面行为零改动：字段 from/to/description/apis/types/file/line/span（required 6 项）与形状契约保持；既有断言复跑 | 回归 |
| `RelationSpec` | 回归 | 接口面行为零改动：字段 to/desc/apis/types/action（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `RelationTally` | 回归 | 接口面行为零改动：字段 created/updated/deleted/unchanged（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `Reorder` | 回归 | 接口面行为零改动：字段 moved/blocks（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `RollupEdge` | 回归 | 接口面行为零改动：字段 from/to（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `RollupGroup` | 回归 | 接口面行为零改动：字段 target/description/apis/types/edges（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `RustError` | 回归 | 接口面行为零改动：封闭词表 Syntax / Invalid 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `RustResolver` | 回归 | 接口面行为零改动：Rust specifier 解析器（crate 清单 + 模块路径 → 文件表 + 建树期 `unresolved`）；既有断言复跑 | 回归 |
| `ScanInput` | 回归 | 接口面行为零改动：字段 root/files/exclude/elements/cancel（required 4 项）与形状契约保持；既有断言复跑 | 回归 |
| `ScanOutcome` | 回归 | 接口面行为零改动：字段 report/edges（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `SearchOutcome` | 回归 | 接口面行为零改动：字段 element_fqns/doc（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `SearchScope` | 回归 | 接口面行为零改动：封闭词表 elements / doc / all 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `SourceParser` | 回归 | 接口面行为零改动：单文件解析契约（关联函数；既有断言复跑 | 回归 |
| `SourceSpan` | 回归 | 接口面行为零改动：字段 start/end（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `StarExport` | 回归 | 接口面行为零改动：字段 specifier/type_only（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `SubtreeRollup` | 回归 | 接口面行为零改动：字段 outgoing/incoming（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `SubtreeSlice` | 回归 | 接口面行为零改动：字段 tree/members/internal/incoming/outgoing（required 5 项）与形状契约保持；既有断言复跑 | 回归 |
| `TomlParser` | 回归 | 接口面行为零改动：TOML 源解析器（[`SourceParser`] 的唯一实现）；既有断言复跑 | 回归 |
| `TsResolver` | 回归 | 接口面行为零改动：TS / JS specifier 解析器（观察根 + 就近 tsconfig 缓存 + 按配置树缓存的 resolv…；既有断言复跑 | 回归 |
| `TypeDecl` | 回归 | 接口面行为零改动：字段 name/line/is_interface/declares_constructor/ancestors/members/type_only（required 7 项）与形状契约保持；既有断言复跑 | 回归 |
| `Visibility` | 回归 | 接口面行为零改动：封闭词表 External / CrateOnly / Unused / TestOnly 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `WriteAction` | 回归 | 接口面行为零改动：封闭词表 Upsert / Delete 逐值可辨、零新增变体；既有断言复跑 | 回归 |
| `WriteCounts` | 回归 | 接口面行为零改动：字段 elements/relations（required 2 项）与形状契约保持；既有断言复跑 | 回归 |
| `WriteOutcome` | 回归 | 接口面行为零改动：字段 write/warnings/changed/created/relations/counts/model/reordered（required 8 项）与形状契约保持；既有断言复跑 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（真实 `TempDir` + 真实源码 / 模型 / 契约盘面） | `bootstrap` / `extract_crate` / `validate_schema存量语料零回归` / `tests/golden_test.rs` 走 `std::env::temp_dir()` 自建 RAII `TempDir` + 真实 `graph/model/*.toml` / `.schema.json` / 源文件；**不注入 fs 替身**——草稿落盘闭环、`extract_crate` 模块树定位与模型目录读面都依赖真实盘面，替身会让「`#[path]` 模块定位」「8 份 outcome schema 红期」不可辨 | `api/mod_test.rs` bootstrap 行 / `api/extract/rust_test.rs` `extract_crate` 行 / `api/schema_test.rs` 存量语料行 / `tests/golden_test.rs` |
| 无 mock（内存构造 + 纯函数） | `extract_file` / `quote_like` / `schema_type` / `normalize_signature` / `signature_of` / `verify_defs` / `validate_schema` / `Contract::from_schema` / `emit::{rust,ts}::render` 全以内存源串 / `serde_json::json!` / 内存 `Contract` / `ApiSymbol` 直驱；零读盘、零进程边界依赖 | `api/extract/*_test.rs` 非 `extract_crate` 行 / `api/schema_test.rs` throw / outcome 行 / `api/emit/*_test.rs` 行 / `api/contract_test.rs` 行 |
| 无 mock（源码自证 `include_str!`） | 单点、计数、零命中、签名锚、描述同文一律读真实源文件（`rust.rs` / `mod.rs` / `schema.rs` / `emit/{rust,ts}.rs` / `lib.rs` / `lib.i.rs` / `Archi.schema.json`），**形态类断言先剔注释行再计数**；零读盘抽象、零环境垫片 | `rust_test.rs` 自证行 / `api/mod_test.rs` `schema_draft` / `extract_element` 锚 / `api/extract/mod_test.rs` 单点行 / `api/emit/*_test.rs` 产品面自证 / `lib_test.rs` 契约同源行 |
| 无 mock（金样纯文本对拍） | `tests/golden_test.rs` 走真实 `parse_dir → render` 链路与真实 `tests/corpus/emit/**/*.golden` 文本；`DESKTOP_GOLDEN_REWRITE=1` 只重写快照，判定仍按登记面执行；不手改金样 | `语料emit金样摘要重录` / `golden登记与语料零回归` |
| 无 mock（零时钟 / 零网络 / 零子进程 / 零随机） | 唯一外部状态是 `TempDir` 路径与进程 id；不注入时钟 / 网络 / 子进程替身；`archi_check` / 报告读数不进单元测试（见 `## 不可测试项`） | 全部用例 |
| 不替身内部模块 | 不 mock `naming::function_alias` / `contract::is_constructor` / `extract::*` / `schema::*` / `emit::*`：伴生名过滤必须与写闸同源、草稿必须真实过 `validate_schema`、渲染必须与真实 `Contract` / `schema` 组合——替身会让「草稿原样过写闸」「两槽模板原生硬编码」失去可判形态 | `bootstrap` 全部行 / `emit` 两槽行 / `validate_schema` 行 |

---

## 间接覆盖

<!-- 本次修改 / 新增的内部文件（入口已声明模块 `Backend.Core.Archi` 内、导出不在契约测试面内或未设直接用例）逐条登记；未修改 / 未新增的既有内部文件不登记。 -->

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|----------|----------|--------------------|------|
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust.rs`（改） | `extract_file的type别名抽取` / `extract_file的type别名可见性四值` / `extract_crate的type别名重导出路径` / `extract_crate的type别名glob提升` / `extract_crate与extract_file的type别名同源` / `extract_file的barefn原文` / `extract_file的return位Result拆分` / `extract_file的Result边界` / `file形参保持私有与face形参` / `rust侧源码doc抽取面口径` 等行（经 `extract_file` / `extract_crate` 公开入口直接观测）；私有 `walk_items` / `push_type` / `function_symbol_with` / `convert_type` / `quote_like` / `mark_declared_pub` 只经这两个入口与源码自证观察，**不另设直接用例** | `design.md` C1 与变更清单「修改文件」行（`walk_items` 新臂 + `push_type` face 形参 + `quote_like` BareFn + 返回位拆分 + `convert_type` 删 Result 分支） |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/extract/mod.rs`（改） | `normalize_signature全api_type十值` / `normalize_signature的throw短形` / `signature_of的throw读取` / `normalize_signature与signature_of同短形（含throw）` / `schema_type的outcome分支退役` / `render短形十值全可辨` / `ApiType十变体与ApiSymbol字段面` + 既有分派与单点回归行；私有 `render` / `nullable_inner` 只经公开函数观察 | `design.md` C2 与变更清单「修改文件」行（`ApiType` 删 `Outcome` / `ApiSymbol` 加 `throw` / 两签名函数读 `throw` / `schema_type` 删 `outcome` 分支 / doc 同文） |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/extract/ts.rs`（改） | `extract_file的参数与返回类型` / `箭头函数为操作` / `Promise边界` / `TS抽取符号的throw字段恒None` + `TS抽取既有面回归`；私有 `convert_type` / `generic_argument` 只经 `extract_file` 观察 | `design.md` C2 与变更清单「修改文件」行（`Promise` 直取 `generic_argument(0)` + 3 处字面量补 `throw: None`） |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs`（改） | `bootstrap伴生名过滤_IsIdentifier` / `bootstrap真类型不误伤与冲突丢类型保op` / `bootstrap伴生名过滤名单同源与不按后缀猜` / `bootstrap草稿类型别名RHS投影（标量/容器）` / `bootstrap草稿类型别名RHS投影（具名/元组/泛型壳）` / `bootstrap草稿类型条目缺省回落与TS不入投影` / `bootstrap草稿throw写出` / `bootstrap的outcome草稿原样过写闸` / `bootstrap草稿值位三种形态` / `draft_function的throw与json_type无Outcome` / `schema_draft类型条目分派识别条件` + 机制保留与签名锚行；私有 `schema_draft` / `entry_type` / `draft_function` / `json_type` / `parse_common` 只经 `bootstrap` / `meta` 公开面观察 | `design.md` C3 / C7 与变更清单「修改文件」行（B 过滤 + D2 `entry_type` + `draft_function` 写 `throw` + `json_type` 删 `Outcome` + doc 同文） |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs`（改） | `verify_defs值位throw根三处点名` / `verify_defs值位throw合法形态放行` / `verify_defs值位throw不是值位允许键` / `verify_class_members构造器禁throw` / `verify_defs值位七根与四个下行口` / `verify_defs值位映射键派生自规则表` / `validate_schema的outcome表外键` / `validate_schema的throw整链过闸` / `schema源码doc值位根随动` + 判据面零改动回归行；私有 `visit_function_value_roots` / `verify_class_members` / `protocol_value_keys` / `visit_value` 只经 `verify_defs` / `validate_schema` 观察 | `design.md` C4 / C7 与变更清单「修改文件」行（值位根加 `throw` + 构造器禁 `throw` + 空表归零） |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/common.json`（改） | `parse_common解析资产为协议名到语言槽位` / `资产键为协议名字而非小写承载键` / `meta携带映射表且与解析点同源` / `common.json机制保留` / `bootstrap的outcome草稿原样过写闸`（草稿零 `outcome`） | `design.md` C7 与变更清单「修改文件」行（内容置 `{}`；文件 / 解析 / 载元机制保留） |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs`（改） | `render的outcome为result（改写为throw两槽）` / `render的throw两槽三处` / `render的throw缺省返回兜底` / `common_type空表回落普通分派` / `common_type按表展开且随表变化` / `渲染器产品面零硬编码映射串` / `render的facet保守不推eq` / `Outcome直接渲染夹具改写（rust）` + 既有渲染回归；私有 `op_function_type` / `method_signature` / `function_pointer` / `common_type` / `value_type` 只经 `render` 观察 | `design.md` C5 与变更清单「修改文件」行（三处读 `throw` → `Result<T, E>`，两槽原生硬编码，`T` 缺省 `()`） |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts.rs`（改） | `render的可选参数与outcome信封（改写为throw两槽）` / `render的throw两处` / `render的throw缺省返回` / `render的映射规则先于nullable（outcome边界改写）` / `render的数组元素位映射规则与嵌套` / `common_type空表回落普通分派` / `common_type按表展开且随表变化` / `渲染器产品面零硬编码映射串` / `render值声明不套整签名包装` + `TS渲染既有面回归`；私有 `return_text` / `function_type` / `common_type` / `value_type` 只经 `render` 观察 | `design.md` C6 与变更清单「修改文件」行（`return_text` / `function_type` 读 `throw` → `{ ok: T } \| { err: E }`，两槽原生硬编码，`T` 缺省 `void`） |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`（生成物，design 相位已重生成） | `契约同源throw与ApiSymbol字段` / `源码doc与schema描述同文`（`lib.i.rs` 声明副本含 `pub throw: Option<ApiType>`、`ApiType` 10 变体、doc 同文、`Eq` derive 下降属 Q3 预期）；`crate根出口面零随动`（`#[path="lib.i.rs"]` 接线编译闭合） | `design.md` C8 注与 Q3（生成物唯一通道 `archi_contract(generate)`；MUST NOT 手改） |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/tests/corpus/emit/**`（10 份 `*.golden`，改：摘要重录） | `语料emit金样摘要重录` / `golden登记与语料零回归`（经 `tests/golden_test.rs` 真实链路对拍） | `design.md` C9 与 AC-9（10 份金样仅头注释 `common.json@sha256:` 摘要行随 `common.json` 置空重录；MUST NOT 手改） |

---

## 不可测试项

1. **契约与 design.md 一致性核对结论与计数措辞差异（非缺口，留痕）**：`Archi.schema.json` 在盘且非空（`properties` 54 键 = 9 op + 45 类型导出；`$defs` 166 项 = `archi_detail` 返回的 166 具名类型），而 `design.md`「涉及模块 / 接口面」两处自述「`properties` 45 键 = 9 op + 36 类型导出、`$defs` 157 项」——两组计数均相差 9（45 vs 54、36 vs 45、157 vs 166），属设计文稿的旧快照措辞。**逐条核对无条目级不一致**：`design.md`「公共函数 / API」表零增量（9 op：`is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` / `load_config`）与 `properties` 的 9 个 `x-function` 键逐一同名同项；「类型定义」表 5 行（`ApiType` / `ApiSymbol` / `ApiSymbolKind` / `SymbolFace` / `CommonRule`）全部在 `$defs` 且结构 / 描述与 DD16 附逐字一致；接口定义本次修改条目（上述 5 项 + `ApiSymbol.returns` / `throw` 字段描述）全部在 `design.md` 有说明。⇒ 一致性核对通过；本设计以 `archi_detail` 返回的 9 op + 166 具名类型为测试面，计数差仅作留痕、不阻塞用例派生。另：`design.md` Q4 已显式修订 proposal 的「接口面留白 / 无可用契约」口径——接口在盘且非空、9 op 零增删，本设计按有效契约处理。
2. **红期与数据迁移（AC-9 / AC-7 后半 / Q7 / Q8 / DD14）**：`common.json` 置空后 `protocol_value_keys()` 归零，值位 `outcome` 成表外键；模型目录 8 份含 `outcome` 的 schema（`Backend.Core.Archi` 7 处、`Backend.Shell` 67 处、`Backend.Core.Checks` 7 处、`Backend.Core.Workflow` 2 处、`Backend.Infra.AgentRuntime` 4 处、`Backend.Infra.Exec`、`Backend.Infra.VcsRuntime`、`Backend.Infra.Watch`）在数据迁移前逐份 `validate_schema` 失败 ⇒ `api/schema_test.rs::validate_schema存量语料零回归` 红、`load_contracts` 停摆、`archi check` 门禁 `CheckError::Config` 属**红期接受的唯一红项**；`90` 处 `outcome` 数据与 `74` 处 `returns` 上挂的 `x-common: {"note":"错误面：…"}` 的迁移归发布门槛后的独立批（AGENT.md「Release-gated file format changes」），本批 MUST NOT 迁数据、MUST NOT 加 `config.json` `ignore`、MUST NOT 删断言 / 改测试消红。`Archi.schema.json` 的 7 个 op 仍带 `{"outcome": <ref>}` 返回位数据（如 `resolve` / `edge_facts` / `trace_*` / `load_config` 的 `returns`）属同一数据遗留（设计「9 op 零增删、签名不变」口径与 Q7；规则生效前在盘），其接口面描述仍如实作为回归条目派生，不在本批测试中断言整份 `Archi.schema.json` 过写闸（该断言归红期接受项）。`reports/` 的实测计数、`archi_check` 的 `errors` / `apiErrors` / `structuralErrors` / `artifacts` 三列读数与 `git status` 零 diff 面不设单元测试单元。
3. **生成物重刷时点（DD14 方案 ① / 风险 1）**：本批**不重刷** 25 份 `.i.rs` 头注释 `common.json@sha256:` 摘要（`common.json` 置空后 stale），**迁移批**与 `archi_contract(generate)` 重刷同提交；本批 MUST NOT 以「`api:check` / `api:export` 零 diff」为验收条件；MUST NOT 手改生成物。唯一已重刷的 `.i.rs` 是 design 相位契约面改动重生成的 `crates/core/archi/src/lib.i.rs`（摘要行未变）。语料金样 `tests/corpus/emit/**` 10 份（无 `outcome`）可在本批以 `DESKTOP_GOLDEN_REWRITE=1` 重录（只应 diff 摘要行，人工确认）。此项为文件 / 命令读数，无单元测试单元。
4. **AC-10 读数与卫生（非单元测试面）**：① 3 条新 `apiUndeclared`（`Backend.Core.Orchestration.Port` 一条含 `BoxTurnFuture` / `BoxToolFuture` / `BoxDiffFuture`、`Backend.Core.Orchestration.State` 的 `NodeKey`、`Backend.Infra.AgentRuntime` 的 `ResumeTranscript`），均 `warn` 档、不进 `passed`；② `<F>` 豁免自本批起生效：`Backend.Core.Archi` 的 9 个 `<F>` 与 `Backend.Infra.ArchiRuntime` 的 `FileStem` 经 `companion_map` 豁免零新报、`apiMissing` 零变化；③ 不补 schema `$defs`、不加 `config.json` `ignore`、BUDGET 不修；实测计数（3 条 / 5 名）与名单写入 `openspec/changes/archi-rust-type-alias-extraction/reports/`；④ `archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors`，`artifacts` 三列保持空；⑤ 模型声明 `.dev-team/architecture/graph/model/*.toml` 逐字不动（零 `archi_element` / `archi_relation`）；⑥ 生成物零手改。上述均为 `git status` / `archi_check` / 单点对拍读数与文件面，不设单元测试单元；判据求值 / 首错序 / 档位 / 词汇零改动由 `api/check_test.rs` 既有断言复跑（回归行）承载，`Backend.Core.Orchestration.Port` / `State` / `Backend.Infra.AgentRuntime` 的代码 / 契约 / 模型零改动亦为文件面事实。
5. **AC-8 规格 / 版本 / 无归属文件面**：`openspec/specs/desktop-archi-api/spec.md`（rust.rs 职责行补 `type`、face 表行补「type 别名 `Type`」、`outcome` 相关处改 `throw` 口径）与 `desktop-archi-api-check` 的归档合并归归档相位；`packages/desktop/package.json` 的 `version` `0.8.4` → `0.8.5`（唯一改动键，`### 无归属`）与 `src-tauri/tauri.conf.json` 跟随、`src-tauri/Cargo.toml` 的 `version = "0.1.0"` 逐字不变；`Archi.md` 零改动、模型声明 `*.toml` 逐字不动、`openspec/changes/archi-rust-type-alias-extraction/**` 文稿与 `reports/` 实测报告落盘、`bindings.ts` / `bindings.zod.ts` 零 diff、`views/architecture/**` 零改动——均为规格文本 / 文件读数与 `git diff` 核对面，含 `### 无归属` 段全部文件，不设测试单元（契约同源与源码 doc 同文已在 `lib_test.rs` 有测试行）。
6. **AC-1 / spec 场景 A 的夹具措辞歧义（不静默选边，留痕）**：proposal AC-1 与 `specs/desktop-archi-api/spec.md` 的「子模块与重导出路径」场景字面写夹具 A `mod inner;`（`inner.rs` 含 `pub type Alias = u8;`）且期望 `Alias` 为 `External`；按既有 `walk_modules` 可达性语义（`inner_reachable = reachable && is_pub(mod.vis)`，私有文件模块既非 `pub mod` 链也非 glob 边可达，`declared_pub` 后提升要求模块可达），私有 `mod inner;` 内 `pub type` 应为 `CrateOnly`（与既有 `pub fn` 可见性同口径；`Alias` 的 `External` 正例需 `pub mod inner;` 或 `mod inner;` + `pub use inner::Alias;`）。本设计的用例落法：`pub mod inner;` + `inner.rs` `pub type Alias = u8;` → `External` 正例；内联私有 `mod hidden { pub type H = u8; }` 与私有文件 `mod inner;`（无 `pub use` / glob 边）→ `CrateOnly` 对照；`pub use inner::Alias;`（Name 叶）与 `pub use inner::Alias as B;`（Rename 叶）分列独立行。若实现按字面把私有 `mod inner;` 的 `pub type` 提为 `External`，将与既有 `pub fn` 可达性语义分叉，MUST 以既有可达性为准（规格措辞待校，不阻塞用例）。
