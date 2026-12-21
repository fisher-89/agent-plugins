# 设计: archi-rust-type-alias-extraction

> **输入**：`proposal.md`（范围 / 决策表 / AC-1…AC-10）+ `explore.md`（§1–§10 全部已决）+ 能力 delta `specs/desktop-archi-api/spec.md`（MODIFIED ×4 + ADDED ×2）与 `specs/desktop-archi-api-check/spec.md`（ADDED ×1）。
> **本相位落盘**：本 change 的 `design.md` + `tasks.md`；**契约面同批落盘**两件——`.dev-team/architecture/models/Backend/Core/Archi.schema.json`（契约面 4 处 `$defs` 改动：`ApiType.oneOf` 删 `Outcome` 分支（11 → 10）/ `ApiSymbol` 新增 `throw`（`anyOf [$ref, null]`）并进 `required` / `ApiSymbolKind` · `SymbolFace` · `CommonRule` 的 description 随源码 doc 同文）与 `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`（经 `archi_contract(action = "generate")` 重生成：`written = ["packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs"]`、其余 24 份 `unchanged`、`conflicts = []`）。**零源码、零模型声明**：`.dev-team/architecture/graph/model/*.toml` 逐字不动（零 `archi_element` / `archi_relation`）；`Archi.md` 全文已读、零受影响表述（零改动）；本相位不手改任何生成物。

## 与 proposal 的对齐说明

| 项 | proposal | 模型 / 磁盘读数（本相位实测） | 处置 |
|---|---|---|---|
| `### 涉及模块` 10 组 | `Backend.Core.Archi`（修改）+ 9 组旁观（`Backend.Shell` / `Backend.Core.Checks` / `Backend.Core.Workflow` / `Backend.Infra.AgentRuntime` / `Backend.Infra.Exec` / `Backend.Infra.VcsRuntime` / `Backend.Infra.Watch` / `Backend.Core.Orchestration.Port` / `Backend.Core.Orchestration.State`） | `archi_detail` 逐组：`Backend.Core.Archi` = `package`、`entry = packages/desktop/src-tauri/crates/core/archi/src/lib.rs`、`path = ["./packages/desktop/src-tauri/crates/core/archi/"]`、`api = declared`；9 组旁观 kind / entry / path 与 proposal「预期 path」逐项一致（见下「涉及模块对齐（旁观 9 组）」） | **零重分组**：仅 `Backend.Core.Archi` 有文件改动 → 入变更清单的唯一模块分组；9 组旁观**零文件改动**（见下表与 `### 无归属`） |
| `### 禁止修改模块` 4 组 | `Backend.Infra.ArchiRuntime` / `Backend.Core.Foundation` / `Desktop.Views.Architecture` / `Backend.Core.Orchestration`（根元素） | 经 `archi_detail` 覆盖范围翻译为文件，写入 `### 禁止修改文件` | **全部零改动**，不入变更清单 |
| 拓扑零改动 | 不新建元素、不新增 / 改动边 | 本相位 `archi_element` / `archi_relation` 零调用；`.dev-team/architecture/graph/model/*.toml` 逐字不动 | 拓扑零改动；`archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors` |
| 接口面口径 | api 列写「**本相位不写 `.schema.json`——接口面留白 / 无可用契约**（接口真相由实现相位定稿）」 | `Archi.schema.json` **在盘且非空**（`properties` 45 键 = 9 op + 36 类型导出、`$defs` 157 项；本相位改动前后字节 195563 → 195975）；本变更受影响键 `ApiType` / `ApiSymbol` / `ApiSymbolKind` / `SymbolFace` / `CommonRule` **都在 `properties` 导出面**（`$defs` 同名 `$ref` 导出）⇒ 既不是「接口面留白」，也不属 crate 内面 | **显式修订 proposal 该格口径（不静默分叉）**：按「契约与 design.md 一致」把契约面改动**同批写进 `Archi.schema.json`** 并 `archi_contract(generate)` 重生成 `lib.i.rs`（本相位已落盘）；`design.md` 的「类型定义」表 5 行即这 5 个同名 `$defs` 条目 |
| 契约资产 | doc：无（`Archi.md` 本相位不更新）；api：见上 | `Archi.md` 全文已读：`outcome` / `Outcome` / `ApiType` / `ApiSymbol` / `SymbolFace` / `common` / `pub type` 零命中（grep 空）⇒ 无被本变更推翻的表述；`Archi.schema.json` / `lib.i.rs` 已按上格同批改（见 C8） | `Archi.md` **零改动**（与 proposal `doc = 无` 一致）；接口定义与生成物已落盘（`lib.i.rs` 的 diff 见 C8 注） |
| 存量读数（本相位实测） | `archi_check` 基线：`status = warnings` / `passed = true` / `errors` / `apiErrors` / `structuralErrors` 空；`artifacts` 三列空；`undeclaredDependency` 28 / `apiEntryMissing` 30 / `docMissing` 23 / `schemaMissing` 21；`config.json` ignore 零新增 | 契约改动**前后各跑一次 `archi_check`，两次读数逐字相同**：`status = warnings`、`passed = true`、`errors = []`、`apiErrors = []`、`structuralErrors = []`、`artifacts = { mismatched: [], orphaned: [], missing: [] }`；聚合 warn `undeclaredDependency 28` / `apiEntryMissing 30` / `docMissing 23` / `schemaMissing 21`；`modelWarnings.apiWithoutPath 6`；`apiUndeclared` 0 条（当前基线无该读数）；基线报告在盘 `reports/archi/20261221T1348318011093Z.json`（apiFindings 74 = 30 + 23 + 21、warnings 28、suppressed 41） | 与 proposal 数字一致；实现相位以本基线比对「不新增」（AC-10）；契约改动未动任何判据读数 |
| 版本基线 | AC-8：`package.json` patch +1 | `packages/desktop/package.json` `version = "0.8.4"`；`src-tauri/tauri.conf.json` `"version": "../package.json"`；`src-tauri/Cargo.toml` `version = "0.1.0"` | 实现相位 `0.8.4` → `0.8.5`（唯一改动键；`tauri.conf.json` 跟随、`Cargo.toml` 版本行 MUST NOT 随动） |
| spec | AC-8：`openspec/specs/desktop-archi-api/spec.md` 的 rust.rs 职责行补 `type`、face 表行补「type 别名 `Type`」、`outcome` 相关处改 `throw` 口径 | delta 两份已在盘（`desktop-archi-api`：MODIFIED 4 + ADDED 2 + Module Contract；`desktop-archi-api-check`：ADDED 1 + Module Contract）；主 spec（`openspec/specs/**`）本批不手改 | 归档时按 delta 合并（实现批不动主 spec） |
| 台账基线（本相位实测） | — | `cargo test -p archi --lib`：2273 passed / 0 failed；`cargo test -p archi --test golden_test`：23 passed / 0 failed；`cargo check -p archi --tests`：零告警 | 契约改动零回归；实现相位以本基线比对 |

### 涉及模块对齐（旁观 9 组 · 零文件改动）

> 以下 9 组在 proposal `### 涉及模块` 之中，但**本批零文件改动**（红期旁观 / 判据读数），故不入变更清单的模块分组；数值取 `archi_detail` 读数。

| 模块 FQN | kind | 入口（模型声明） | 覆盖（模型声明） | 本批文件改动 | 原因 |
|---|---|---|---|---|---|
| `Backend.Shell` | `module` | `packages/desktop/src-tauri/src/lib.rs` | `./packages/desktop/src-tauri/src/` | 无 | 契约数据含 `outcome` 67 处 → 规则批改后写闸红（红期）；数据迁移归发布后独立批（DD14 / Q7） |
| `Backend.Core.Checks` | `package` | `packages/desktop/src-tauri/crates/core/checks/src/lib.rs` | `./packages/desktop/src-tauri/crates/core/checks/` | 无 | 同上，`outcome` 7 处 |
| `Backend.Core.Workflow` | `package` | `packages/desktop/src-tauri/crates/core/workflow/src/lib.rs` | `./packages/desktop/src-tauri/crates/core/workflow/` | 无 | 同上，`outcome` 2 处 |
| `Backend.Infra.AgentRuntime` | `package` | `packages/desktop/src-tauri/crates/infra/agent/src/lib.rs` | `./packages/desktop/src-tauri/crates/infra/agent/` | 无 | 同上 `outcome` 4 处；判据读数新增 1 条 `apiUndeclared`（warn，`ResumeTranscript`，DD15） |
| `Backend.Infra.Exec` | `package` | `packages/desktop/src-tauri/crates/infra/exec/src/lib.rs` | `./packages/desktop/src-tauri/crates/infra/exec/` | 无 | 同上，`outcome` 1 处 |
| `Backend.Infra.VcsRuntime` | `package` | `packages/desktop/src-tauri/crates/infra/vcs/src/lib.rs` | `./packages/desktop/src-tauri/crates/infra/vcs/` | 无 | 同上，`outcome` 1 处 |
| `Backend.Infra.Watch` | `package` | `packages/desktop/src-tauri/crates/infra/watch/src/lib.rs` | `./packages/desktop/src-tauri/crates/infra/watch/` | 无 | 同上，`outcome` 1 处 |
| `Backend.Core.Orchestration.Port` | `module` | `packages/desktop/src-tauri/crates/core/orchestration/src/port.rs` | `./packages/desktop/src-tauri/crates/core/orchestration/src/port.rs`、`./packages/desktop/src-tauri/crates/core/orchestration/src/port_test.rs` | 无 | 判据读数：3 个手写 `pub type` 进导出集 ⇒ 新增 1 条 `apiUndeclared`（warn，`BoxTurnFuture` / `BoxToolFuture` / `BoxDiffFuture`，DD15）；代码 / 契约 / 模型零改动 |
| `Backend.Core.Orchestration.State` | `module` | `packages/desktop/src-tauri/crates/core/orchestration/src/state.rs` | `./packages/desktop/src-tauri/crates/core/orchestration/src/state.rs`、`./packages/desktop/src-tauri/crates/core/orchestration/src/state_test.rs` | 无 | 同上，`NodeKey` 进导出集 ⇒ 新增 1 条 `apiUndeclared`（warn，DD15） |

### 验收标准落点

| AC | 落点 |
|---|---|
| AC-1 A 抽取 | **C1**（`walk_items` 增 `Item::Type` 臂 / `push_type` 第 4 形参 `face` 四调用点 / `mark_declared_pub` 必调 / `returns = convert_type(&item_type.ty)`）；任务 Step 1；`### crate 内面改动` 的 `walk_items` / `push_type` 行 |
| AC-2 `quote_like` BareFn 与自证锚 | **C1**（`quote_like` 的 `Type::BareFn` 臂；`convert_type` 不变 ⇒ `Unknown("fn(&str) -> bool")`）；源码自证钉点复核（`file: file.to_owned(),` 恰 2、`fn walk_items(` / `fn function_symbol(` 各恰 1、四内部函数零 `pub fn` 升格、`Visibility::*` 恰 23、6 退役词零命中、`syn::parse_file` 恰 4、零 `regex`）；任务 Step 2 |
| AC-3 B 草稿过滤 | **C3**（`schema_draft` 体内现算 `companions`（`owner` 空 ∧ `Function` ∧ `!is_constructor` → `naming::function_alias`），非 Function 循环 `.filter(!companions.contains)`；签名逐字不变，字面恰 1 处；丢类型保 op）；任务 Step 4 |
| AC-4 D2 草稿投影 | **C3**（新增私有 `entry_type(&ApiType) -> String` + 识别条件 `kind == Type ∧ face == Type ∧ returns 非缺省`（`Unknown("")` / `Unknown("()")` 算缺省）；`Named` → `{"x-common":{"note":"待剪枝：类型别名 → <name>"}}`；`List` / `Map` 内层走 `json_type`；TS interface / type alias 的 `returns = Unknown("")` 不入投影；`extract::extract_element(` 恰 2 处不动）；任务 Step 5 |
| AC-5 T 形状与值位根 | **C4**（`visit_function_value_roots` 加第三根 `throw`；`verify_class_members` 的 `x-constructor` 加 `throw` 禁项；`throw` 不入值位允许集——值位对象里写 `throw` 即表外键 `ApiError`；`x-function` 内层仍自由形状）；任务 Step 8 |
| AC-6 T 渲染与草稿 | **C5**（`op_function_type` / `method_signature` / `function_pointer` 读 `throw` → `Result<T, E>`，`T` 缺省 `Result<(), E>`，两槽模板原生硬编码）；**C6**（`return_text` / `function_type` 读 `throw` → `{ ok: T } \| { err: E }`，`T` 缺省 `{ ok: void } \| { err: E }`）；**C3**（`draft_function` 见 `throw` 写 `"throw": <json_type(throw)>`；`json_type` 删 `Outcome` 臂）；**C7**（`common_type` 保留空转，空表恒 `None`）；任务 Step 9–10 |
| AC-7 T 模型与通道退役 | **C2**（`ApiType` 删 `Outcome`（11 → 10）、`render` 删 `result<…>` 臂、`schema_type` 删 `outcome` 分支、`ApiSymbol.throw: Option<ApiType>`、`normalize_signature` / `signature_of` 读 `throw` → `result<T, E>`）；**C1**（`convert_type` 删 `"Result"` 分支；返回位 `Result<A, B>` 拆分）；**C2/TS**（`Promise<T>` → 内层 `T`）；**C7**（`common.json` 置 `{}`、`protocol_value_keys()` 归零、`outcome` 键从此 `ApiError`）；任务 Step 6–10 |
| AC-8 契约与文档同步 | **C8**（`Archi.schema.json` 已落盘：`ApiType` / `ApiSymbol` 结构改动 + 三处 description；`lib.i.rs` 经 `archi_contract(generate)` 重生成）；源码 doc 随动（`api/extract/rust.rs` 抽取面段；`api/extract/mod.rs` 的 `ApiSymbolKind::Type` / `SymbolFace` / `ApiSymbol.returns`·`throw`；`api/mod.rs` 的 `CommonRule`——逐字文本见 DD16）；`package.json` `0.8.4` → `0.8.5`（`### 无归属`）；主 spec 归档按 delta 合并；任务 Step 3 / 7 / 11 |
| AC-9 语料与红期 | **C9**（既有断言随动逐条见 C9；`tests/corpus/emit/**` 10 份 `.golden` 随 `common.json` 摘要重录）；**DD14 / Q1 / Q7**（红期接受：`validate_schema存量语料零回归` 因 8 份 `outcome` schema 红、`load_contracts` 停摆、门禁 `CheckError::Config`；不得以改数据 / 加 `ignore` 消红）；既有断言随动与语料金样重录归测试相位承接（`tasks.md` 不列测试任务） |
| AC-10 读数与卫生 | **DD15 / Q6**（3 条新 `apiUndeclared` 接受留后：不补 `$defs`、不加 `ignore`）；**Q5**（红期实测口径：取数面 + 判据单点对拍，「3 条 / 5 名」写 `reports/`）；`archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors`、`artifacts` 三列保持空（本相位实测已核）；模型声明文件逐字不动；任务 Step 11 |

## 架构组件 (Architecture Components)

| 组件 | 职责 | 文件位置 | 依赖 | 技术 |
|---|---|---|---|---|
| **C1** Rust 抽取面（A + 返回位拆分 + BareFn） | `walk_items` 增 `syn::Item::Type` 臂 → `push_type(…, ApiSymbolKind::Type, SymbolFace::Type, …)` + `mark_declared_pub`；`push_type` 增第 4 形参 `face: SymbolFace`（四调用点各传）、体内 `match kind` 的 face 映射删除；`returns = convert_type(&item_type.ty)`（R1）；`quote_like` 补 `Type::BareFn`；`convert_type` 删 `"Result"` 分支；`function_symbol_with` 返回位拆外层 `Result<A, B>` → `returns = convert_type(A)` / `throw = Some(convert_type(B))` | `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust.rs` | `syn`（既有 AST 遍历）；`symbols.get_mut(index)` 回填；`mark_declared_pub`（既有） | 纯 AST walk + 单点装配（复用 `push_type`，不新开第三份 `ApiSymbol` 字面量）；零新解析点、零正则 |
| **C2** 取数器模型与 TS 抽取 | `ApiType` 删 `Outcome` 变体（11 → 10）；`render` 删 `result<…>` 臂；`schema_type` 删 `outcome` 分支；`ApiSymbol` 增 `throw: Option<ApiType>`（`returns` 之后）；`normalize_signature` / `signature_of` 读 `throw` → `result<T, E>`；`SymbolFace` / `ApiSymbolKind::Type` / `ApiSymbol.returns` doc 同文；TS `convert_type` 的 `"Promise"` 改直取 `generic_argument(reference, 0)` | `crates/core/archi/src/api/extract/mod.rs`、`crates/core/archi/src/api/extract/ts.rs` | 既有 `Position` / `nullable_breakdown` / `generic_argument` | 枚举变体删除 + 字段加一（编译器指路补全部字面量）；`is_async` 另记（DD7） |
| **C3** bootstrap 草稿（B + D2 + throw） | `schema_draft` 函数体内现算 `companions`（`owner` 空 ∧ `Function` ∧ `!is_constructor` → `naming::function_alias`），非 Function 循环过滤同名（丢类型保 op）；新增私有 `entry_type(&ApiType) -> String` 条目层投影 + 别名识别分派（`kind == Type ∧ face == Type ∧ returns 非缺省`）；`draft_function` 见 `symbol.throw` 写 `"throw": <json_type(throw)>`（与 `"async": true` 同款）；`json_type` 删 `Outcome` 臂 | `crates/core/archi/src/api/mod.rs` | `api::naming::function_alias`（与写闸同源）、`api::contract::is_constructor`、`api::json_type`（既有）、`ApiSymbolKind` / `SymbolFace`（既有） | 签名不变（`fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String` 字面恰 1 处）——名单与投影都在体内现算；草稿产出严格落条目层允许集 |
| **C4** 写闸（T：throw 值位根 + 构造器禁项） | `visit_function_value_roots` 加第三根 `throw`（与 `params[].schema` / `returns` 同根进 `visit_value`——R1 / R2 / R4 共用一个入口）；`verify_class_members` 的 `x-constructor` 加 `throw` 禁项（与 `returns` / `async: true` 同款）；`protocol_value_keys()` 经空表派生归零；doc / 措辞随动 | `crates/core/archi/src/api/schema.rs` | 既有 `visit_value` / `verify_class_members` / `meta().common` | 只加根与禁项，判据数 / 判序 / 闸数（九道）零改动 |
| **C5** Rust 渲染（throw 两槽） | `op_function_type`、`method_signature`、`function_pointer` 读 `throw` → `Result<T, E>`（`E` 经 `value_type`）；`T` 缺省 → `Result<(), E>`；两槽模板**原生硬编码**（不经 `common.json`）；`common_type` 保留空转；doc 去 Outcome 指称 | `crates/core/archi/src/api/emit/rust.rs` | 既有 `value_type` / `param_list` / `ContractOp.signature`（`contract::from_schema` 的 `x-function` 解包已随 `throw` 出线，零改动） | 在既有签名拼装点读 `throw`（不新增拼装点）；`function_pointer` 经 `method_signature` 自动获得 |
| **C6** TS 渲染（throw 两槽） | `return_text` 读 `throw` → `{ ok: T } \| { err: E }`，`T` 缺省 → `{ ok: void }`；`function_type` 经 `return_text` 获同一形态（其 `common_type(function, …)` 整签名包装查表保留空转，空表恒 `None`）；`async` 外层 `Promise<…>` 既有规则保持（`Promise<{ ok: T } \| { err: E }>`）；`common_type` 保留空转 | `crates/core/archi/src/api/emit/ts.rs` | 既有 `value_type` / `parameter_list` / `nullable_breakdown` | 返回位文本拼装单点是 `return_text`；`function_type` 不做第二份拼装 |
| **C7** 映射规则表退役 | `api/common.json` 内容置 `{}`（文件、`parse_common`、`meta.common`、`common_digest` 机制保留）；`protocol_value_keys()` 由规则表派生 ⇒ 归零（`outcome` 从此值位表外键）；两侧 `common_type` 保留空转（空表恒 `None`） | `crates/core/archi/src/api/common.json`、`crates/core/archi/src/api/mod.rs`（doc）、`api/schema.rs`（doc） | `include_str!` 编译期内嵌（`COMMON_JSON`） | 数据置空、机制不动（DD7）；摘要变 ⇒ 生成物头注释 stale（DD14） |
| **C8** 契约资产（本相位已落盘） | `Archi.schema.json`：`$defs.ApiType.oneOf` 删 `Outcome` 分支、`$defs.ApiSymbol` 加 `throw`（`anyOf [$ref, null]`）进 `required`、`$defs.ApiSymbolKind` / `SymbolFace` / `CommonRule` description 同文、`$defs.ApiSymbol.returns` description 改口径；`lib.i.rs` 经 `archi_contract(generate)` 重生成；`Archi.md` 零改动 | `.dev-team/architecture/models/Backend/Core/Archi.schema.json`、`packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` | `archi_contract(action = "generate")`（唯一写生成物通道；MUST NOT 手改） | 手写真相（schema）先改、生成物随后；写闸每次都回「接口已校验」 |
| **C9** 既有断言随动与语料金样 | 既有断言按新事实改写（逐条见 C9 清单，不新增用例）；`tests/corpus/emit/**` 的 10 份 `.golden` 随 `common.json` 摘要重录（`DESKTOP_GOLDEN_REWRITE=1` + 人工确认 diff 只在头注释摘要行） | `crates/core/archi/src/api/{extract/rust_test.rs, extract/mod_test.rs, extract/ts_test.rs, mod_test.rs, emit/rust_test.rs, emit/ts_test.rs}`、`crates/core/archi/tests/corpus/emit/**` | 既有 `include_str!` 源码锚与既有断言形态 | 只改既有断言 / 既有夹具；**新增用例归测试相位**（本清单不列） |
| **C10** 版本与收口 | `package.json` patch +1（`0.8.4` → `0.8.5`）；AC-10 读数实测落 `reports/`；`archi_check` 复读与零改动核对 | `packages/desktop/package.json`、`openspec/changes/archi-rust-type-alias-extraction/reports/` | 既有版本纪律（`tauri.conf.json` 跟随、`Cargo.toml` 版本行不随动） | JSON patch；实测报告落 change 目录 |

### C9 · 既有断言随动清单（机械改写，不新增用例）

| 文件 | 条目与为什么必须改 |
|---|---|
| `api/extract/rust_test.rs` | `Result<String, String> → Outcome(OwnedString)` 等 `Outcome` / `"Result"` 相关断言（3 处）；`f_never(input: fn())` 的 `Unknown(raw)` 仍过（`raw` 从 `?` 变 `fn()` 无断言冲突） |
| `api/extract/mod_test.rs` | `outcome 信封 → Outcome`（`schema_type` 的 outcome 分支已删）；`Outcome` 短形（`render` 的 `result<…>` 臂已删）；`ApiSymbol` 字面量 2 处补 `throw: None` |
| `api/extract/ts_test.rs` | `Promise<string> → Outcome(Str)`（改 `Str`，`is_async = true`）；`ApiSymbol` 字面量 1 处补 `throw: None` |
| `api/mod_test.rs` | `parse_common解析资产为协议名到语言槽位` / `资产键为协议名字而非小写承载键` / `meta携带映射表且与解析点同源`（`meta.common` 空表）；`bootstrap的outcome草稿原样过写闸` / `bootstrap草稿值位三种形态`（`Outcome` 已退役）；`ApiSymbol` 字面量 2 处补 `throw: None` |
| `api/emit/rust_test.rs` | `Outcome → Result<T, String>` 见证断言；`common_type按表展开且随表变化` / `common_type空表回落普通分派` / `渲染器产品面零硬编码映射串`（模板入渲染器）；`Outcome` 字段 / `eq_able` 映射规则一条（`映射规则字段（Outcome）`） |
| `api/emit/ts_test.rs` | `Outcome 信封展开`；`common_type按表展开且随表变化` / `common_type空表回落普通分派` / `渲染器产品面零硬编码映射串` / `render值声明不套整签名包装`；`Outcome` 边界两处 |
| `api/check_test.rs` | **零改动**（判据面零改动，spec `desktop-archi-api-check` 明说） |
| `tests/corpus/emit/**`（10 份 `.golden`） | `common.json@sha256:<12 位>` 摘要行随 `common.json` 置空 → 重录（`DESKTOP_GOLDEN_REWRITE=1`，人工确认 diff 只在摘要行） |

### C8 注 · `lib.i.rs` 重生成的可见 diff（本相位实测）

- `ApiSymbol`：新增 `pub throw: Option<ApiType>`（在 `returns` 之后）+ `returns` / `throw` doc 行；`ApiSymbolKind::Type` / `SymbolFace` / `CommonRule` 的 doc 行随 description 同文；`ApiType` 删 `Outcome` 变体（11 → 10）。
- **`Eq` derive 下降**：`ApiSymbol` / `ExportSurface` / `TypeDecl` 的 derive 列表从 `… Eq …` 变为无 `Eq`——原因是 `throw` 采用 `anyOf [$ref, null]` 写法后 `eq_able` 对可空 union 判 `false`（与既有 `PairFacts.declared` 同款，见 `emit/rust.rs` 的 `eq_able`）。这是生成声明副本的可预期后果（`#[allow(dead_code)]` 声明副本、零构造点）；**手写真身 `api::extract::ApiSymbol` 仍 derive `Eq`**（`ApiType` 仍 `Eq`）。`cargo check -p archi --tests`、2273 条单元测试、23 条 golden 全绿（本相位实测）。MUST NOT 为保 `Eq` 改用别写法（契约写法已被 spec 钉死）。

## 关键设计决策（DD）

| # | 决策 | 落点 |
|---|---|---|
| DD1 | **kind 复用 `ApiSymbolKind::Type`**（不新增变体）；**`push_type` 增第 4 形参 `face: SymbolFace`**，四个调用点各传（Struct → `Both`、Trait → `Type`、Enum → `Both`、Type → `Type`），体内 `match kind` 的 face 映射删除——`kind` 是声明形态、`face` 是导出类型轴，两者正交（`Type` 这一格同装 struct 与 alias） | `api/extract/rust.rs` |
| DD2 | **alias RHS 复用 `returns`**（R1）：`Item::Type` 臂写 `returns = convert_type(&item_type.ty)`（`symbols.get_mut(index)` 回填），不新增 `ApiSymbol` 字段；新臂 MUST 调 `mark_declared_pub`（漏调 ⇒ 经 glob 边才出线的模块里 `pub type` 停在 `CrateOnly`）；复用 `push_type`，不新开第三份符号装配（`file: file.to_owned(),` 恰 2 处、`fn walk_items(` / `fn function_symbol(` 各恰 1、四内部函数零 `pub fn` 升格；`Visibility::*` 恰 23——新臂不写 `Visibility::` 字面量；6 退役词零命中含注释；`syn::parse_file` 恰 4、零 `regex`） | 同上 |
| DD3 | **`quote_like` 补 `Type::BareFn`**：`fn(<inputs>)[ -> <output>]`（inputs 逐个 `quote_like(&arg.ty)` 以 `, ` 连接；output 按 `syn::ReturnType::Default` 空串 / `Type` ` -> {}`）。`convert_type` 不动：BareFn 仍落 `_ => ApiType::Unknown(quote_like(ty))`，原文从 `?` 变真签名；嵌套深一层实参不求值（`fn(&str) -> Option<u8>` → `fn(&str) -> Option`）是近似留痕 | 同上 |
| DD4 | **B 的冲突裁决：丢类型保 op**。`schema_draft` 体内现算 `companions: BTreeSet<String>`（`owner.is_none() && kind == Function && !contract::is_constructor(&name)` → `naming::function_alias(&name)`），非 Function 循环 `.filter(!companions.contains(&symbol.name))` 静默丢弃（草稿无注释位）。MUST NOT 按 `.i.rs` 后缀 / `Protocol` 后缀猜；不滤 `<C>Protocol` / `<C>Constructor`；`schema_draft` 签名 MUST NOT 变（字面恰 1 处） | `api/mod.rs` |
| DD5 | **D2 投影**：新增私有 `fn entry_type(ty: &ApiType) -> String`——`Str \| OwnedString` → `{"type": "string"}`；`Int` → `{"type": "integer"}`；`Float` → `{"type": "number"}`；`Bool` → `{"type": "boolean"}`；`List(inner)` → `{"type":"array","items": json_type(inner)}`；`Map(inner)` → `{"type":"object","additionalProperties": json_type(inner)}`；`Optional(inner)` → `entry_type(inner)`（折平）；`Named(name)` → `{"x-common":{"note":"待剪枝：类型别名 → <name>"}}`；`Unknown(raw)` → `json_type(ty)`。识别条件：`kind == Type ∧ face == Type ∧ returns 非缺省`（`Unknown("")` / `Unknown("()")` 算缺省 → 原模板）；命中走 `entry_type`，其余仍 `{"type": "object", "description": ""}`；`items` / `additionalProperties` 内走 `json_type`（值位，`$ref` 合法）；TS interface / type alias 的 `returns = Unknown("")` 不入投影 | `api/mod.rs` |
| DD6 | **`throw` 键形状**：`x-function` 内层与 `params` / `returns` / `async` 同级，值是**值位 schema**；`visit_function_value_roots` 加第三根 `throw`（R1 / R2 / R4 共用）；`x-constructor` 的 `x-function` 带 `throw` → `ApiError`（与 `returns` / `async: true` 同款，文案点「构造没有错误通道」）；`throw` 不是值位允许集里的键（值位对象里写 `throw` 即表外键 `ApiError`）；`throw` 不是 Rust 关键字（`paths.rs` 关键字表不含） | `api/schema.rs` |
| DD7 | **`outcome` 同批退役**：`api/common.json` 内容置 `{}`（文件 + `parse_common` + `meta.common` + `common_digest` 机制保留；`common_type` 两侧保留空转，空表恒 `None`）；`protocol_value_keys()` 由规则表派生 ⇒ 归零 ⇒ `outcome` 成值位表外键；`ApiType` 删 `Outcome` 变体（11 → 10）、`render` 删 `result<…>` 臂、`schema_type` 删 `outcome` 分支、`rust.rs convert_type` 删 `"Result"` 分支（非返回位 `Result<…>` 落 `Named("Result")`）；`ts.rs` 的 `"Promise"` 改直取 `generic_argument(reference, 0)`（`is_async` 另记） | `api/common.json`、`api/extract/{mod,rust,ts}.rs`、`api/schema.rs` |
| DD8 | **返回位拆分**：`function_symbol_with` 的 `sig.output` 处，外层路径末段 `Result` ∧ 类型实参 ≥2 → `returns = convert_type(A)`、`throw = Some(convert_type(B))`；**单参 `Result<T>` 不拆**（整型落 `Named("Result")`、`throw = None`，与非返回位同形；Q2） | `api/extract/rust.rs` |
| DD9 | **`ApiSymbol.throw: Option<ApiType>`**（`returns` 之后，字段序与契约 `properties` 序一致）；契约 `$defs.ApiSymbol` 加 `throw`（`{"anyOf":[{"$ref":"#/$defs/ApiType"},{"type":"null"}]}`）并进 `required`；全部 `ApiSymbol { … }` 字面量同批补字段（产品 5 处：`rust.rs` 2 + `ts.rs` 3；测试若干，编译器指路）。**本相位已按此更新契约并重生成 `lib.i.rs`** | `api/extract/mod.rs` 等 + `Archi.schema.json` |
| DD10 | **两槽模板渲染器原生硬编码**（不经 `common.json`）：Rust `Result<T, E>`（`op_function_type` / `method_signature` / `function_pointer` 三处，`E` 经 `value_type(throw, Position::Return, common)`，`T` 缺省 `()` → `Result<(), E>`；`method_signature` 的 `returns == "()"` 早退分支在 `throw` 存在时不折叠——出 `(params) -> Result<(), E>`）；TS `{ ok: T } \| { err: E }`（`return_text` 单点，`T` 缺省 `void`；`async` 外层 `Promise<…>` 既有规则保持）；`function_type` 经 `return_text` 获同一形态（其 `common_type(function, …)` 整签名包装查表保留空转） | `api/emit/rust.rs`、`api/emit/ts.rs` |
| DD11 | **归一短形 `result<T, E>`**：`normalize_signature`（代码侧）与 `signature_of`（契约侧）读 `throw`——有 → `fn(params) -> result<T, E>`（`T = render(returns)`、`E = render(throw)`）；无 → 原形。两侧既有零返回口径不变（代码侧 `Unknown("()")` → `?()`、契约侧缺 `returns` → `()`），本批不新增归一化 | `api/extract/mod.rs` |
| DD12 | **`draft_function` 写 `throw`**：`symbol.throw` 有值 → 在 `returns` 之后追加 `,\n        "throw": <json_type(throw)>`（与 `"async": true` 同款）；`json_type` 删 `Outcome` 臂 | `api/mod.rs` |
| DD13 | **`schema_draft` 无副作用**：草稿不再出任何协议键（`common.json` 空表 ⇒ `json_type` 的 `Outcome` 臂已删）；`bootstrap` 响应形状零变化（`agent` 面零改动） | `api/mod.rs` |
| DD14 | **生成物重刷时点（proposal 风险 1 二选一 · 裁决=方案 ①）**：本批**不重刷** 25 份 `.i.rs` 的头注释 `common.json@sha256:` 摘要（`common.json` 置空后摘要 stale）；**迁移批**（发布后独立批：90 处 `outcome` 数据迁移）与 `archi_contract(generate)` 重刷**同提交**。本批 MUST NOT 以「`api:check` 零 diff」为验收条件；语料金样（`tests/corpus/**`，无 `outcome`）可在本批重录；MUST NOT 手改生成物。**唯一已重刷的 `.i.rs` 是本相位（contract 面改动）重生成的 `crates/core/archi/src/lib.i.rs`**（`common.json` 未置空，摘要行未变） | 实现 / 测试相位；`tasks.md` Step 11 |
| DD15 | **3 条新 `apiUndeclared` 债接受留后**（`Backend.Core.Orchestration.Port` 一条含 3 名 / `State` 的 `NodeKey` / `Backend.Infra.AgentRuntime` 的 `ResumeTranscript`）：warn 档、不进 `passed`；**不补 schema `$defs`、不加 `config.json` `ignore`、本批不修**；实测计数与名单写 `reports/` | 收口（C10） |
| DD16 | **描述同文（本相位已落 schema，实现相位补源码 doc）**：三处 description（`ApiSymbolKind::Type` / `SymbolFace` / `CommonRule`）与两处字段 description（`ApiSymbol.returns` 改口径、新增 `ApiSymbol.throw`）**逐字文本见下节「DD16 附」**；源码 doc 行断开处任选，**join 后必须与 schema description 逐字相等**（既有同文约定：每行去 `/// ` 前缀、去空行后以单空格连接） | schema 已落盘；源码 doc 见 C1/C2 任务 |

### DD16 附 · 描述逐字文本（schema 现文 = 源码 doc 目标）

```text
① $defs.ApiSymbolKind.oneOf[Type].description
   类型（`struct` / `interface` / `class` / `type`）

② $defs.SymbolFace.description（全文；仅 Rust 判定句两处变化）
   符号在目标语言模块里的含义面（**导出类型轴**，与声明形态 [`ApiSymbolKind`] 正交）。 TS 由导出形态的 AST 判定：`export function` / `export const f = (…) => …` 是 `Value`， `export interface` / `export type` 是 `Type`，class 与 enum 两者兼有；`export type {…}` 的透传经 [`SymbolFace::type_only`] 取交集。Rust 由声明形态判定（函数 `Value`、 struct / enum `Both`、trait / type 别名 `Type`）——语言差异只在取数面，判据侧统一读本轴。
   源码 doc 落笔：把 api/extract/mod.rs 的 SymbolFace doc 末行里的 `struct / enum Both、trait Type` 改为 `struct / enum Both、trait / type 别名 Type`（其余行逐字不动；反引号照该行现文保留）。

③ $defs.CommonRule.description（全文）
   跨语言映射规则的一条（`common.json` 解析后的内存形态）。 资产键 = **协议名字**（与 `ApiType` 变体名同形）；本类型的语言槽位是「协议在目标语言里就地展开成什么文本形」的唯一承载（D54 ① / D57 ①）。规则表本期置空（`{}`；机制与查表位保留）——`degraded` / `note` 只作留痕，不驱动渲染。
   源码 doc 落笔（api/mod.rs）：`/// 跨语言映射规则的一条（`common.json` 解析后的内存形态）。` + 空 `///` 行 + 单行正文（去空行后 join 与上文逐字相等，第一行与正文间恰一个空格）。

④ $defs.ApiSymbol.properties.returns.description
   返回类型（`Function`）；类型别名（`kind = Type ∧ face = Type`）也复用本字段存别名 RHS——错误面已拆到 `throw`，本字段只答正常返回

⑤ $defs.ApiSymbol.properties.throw.description
   错误通道（`Function` 才有意义；`x-constructor` 禁 `throw`）：失败面类型，与 `returns` 同值位；无错误面为 `null`
```

## 变更清单 (Change Inventory)

> **登记口径**：本表是**源码文件范围的唯一权威**。路径均为 repo 相对；`### 模块 <FQN>` 的 `入口` / `覆盖` 取 `archi_detail` 读数、`修改意图` 取单值四态；`*_test.rs` 属文件范围登记的一部分——**既有断言**的机械随动写进所在模块的文件表（**新增用例**归独立测试相位、本清单不列）；既有断言改写、语料金样重录与测试执行归测试相位承接（`tasks.md` 不列测试任务）。不含任何「测试单元」列。
> **边界四态**：模块分组（`Backend.Core.Archi`）= 实现相位要改的文件；`### 无归属` = 不属任何模块分组的文件；`### 禁止修改文件` = proposal 禁令经 `archi_detail` 覆盖范围翻译的文件（全部零改动）；`### 公共函数 / API` 与 `### 类型定义` = 契约面（`properties` 导出面）的跨组汇总表；`### crate 内面改动（非契约面）` = 协议无对应 op / 具名类型的 crate 内面条目。

### 模块 `Backend.Core.Archi`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（模型声明；`resolvedEntry.path` 可用、`absence = null`、`problem = null`）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/`（单条）
- **修改意图**：`修改行为`（Rust 取数面识别 `pub type`、bootstrap 草稿过滤伴生名 + 条目层投影、`throw` 错误通道 + `outcome` 退役——写闸 / 渲染 / 草稿 / 契约词汇均变；**契约面 5 个同名 `$defs` 条目已同批落盘**）
- **接口面**：`Archi.schema.json` **在盘且非空**（`properties` 45 键 = 9 op + 36 类型导出；`$defs` 157 项；9 op 零增删）。本相位同批落盘契约面变更：`ApiType`（`oneOf` 删 `Outcome`，11 → 10）/ `ApiSymbol`（增 `throw: Option<ApiType>` 并进 `required`）/ `ApiSymbolKind` · `SymbolFace` · `CommonRule`（description 同文）+ `ApiSymbol.returns` description；`lib.i.rs` 经 `archi_contract(generate)` 重生成（`written` 恰 1 份）；`Archi.md` 零改动（全文已读、无受影响表述）

**新增文件**

<!-- 本模块零新增源文件：`entry_type` / `companions` 均在既有 `api/mod.rs` 的 `schema_draft` 体内；`quote_like` 新臂在既有 `api/extract/rust.rs`；无新模块、无新拓扑元素。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust.rs` | ① **A（DD1 / DD2）**：`walk_items` 增 `syn::Item::Type(item_type)` 臂——`push_type(&item_type.vis, &item_type.ident, item_type.span(), ApiSymbolKind::Type, SymbolFace::Type, reachable, in_test, file, &mut collected.symbols)`，`Some(index)` 时 `mark_declared_pub(collected, index, module, &item_type.vis, in_test)`，并 `returns = convert_type(&item_type.ty)` 回填该符号；`push_type` 第 4 位后插 `face: SymbolFace`（8 → 9 形参，`#[allow(clippy::too_many_arguments)]` 既有）、体内 `face: match kind { … }` 删除、`face` 直接落 `ApiSymbol`；四个调用点各传（Struct → `Both` / Trait → `Type` / Enum → `Both` / Type → `Type`）。② **A（DD3）**：`quote_like` 增 `syn::Type::BareFn` 臂（`fn(<inputs>)[ -> <output>]`）。③ **T（DD7 / DD8）**：`convert_type` 删 `"Result" => ApiType::Outcome(...)` 分支（落 `_ => ApiType::Named(name)`）；`function_symbol_with` 的 `sig.output` 处外层 `Result<A, B>`（末段 `Result` ∧ 实参 ≥2）→ `returns = convert_type(A)`、`throw = Some(convert_type(B))`；其余 → `throw = None`；`ReturnType::Default` → `returns = Unknown("()")`、`throw = None`；`push_type` / `function_symbol_with` 的 `ApiSymbol { … }` 字面量补 `throw`。④ **doc**：模块头抽取面段补 `pub type → 类型（face = Type）`；`quote_like` doc 增 BareFn；`convert_type` doc 去 Result 一行。**自证钉点不动**：`file: file.to_owned(),` 恰 2、`fn walk_items(` / `fn function_symbol(` 各恰 1、四内部函数零 `pub fn` 升格、`Visibility::*` 恰 23、6 退役词零命中、`syn::parse_file` 恰 4、零 `regex` | C1；AC-1 / AC-2 / AC-7 / AC-8 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/extract/mod.rs` | ① **T（DD7）**：`ApiType` 删 `Outcome(Box<ApiType>)` 变体（11 → 10）；`render` 删 `ApiType::Outcome(inner) => format!("result<{}>", …)` 臂；`schema_type` 删 `if let Some(outcome) = schema.get("outcome") { … }` 分支（doc 判序句去 outcome）。② **T（DD9 / DD11）**：`ApiSymbol` 增 `pub throw: Option<ApiType>`（`returns` 之后）；`normalize_signature` 与 `signature_of` 读 `throw` → `fn(params) -> result<T, E>`（无 `throw` 原形）。③ **doc（DD16）**：`ApiSymbolKind::Type` / `SymbolFace` / `ApiSymbol.returns`·`throw` doc 与 schema description 同文 | C2；AC-7 / AC-8 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/extract/ts.rs` | ① **T（DD7）**：`convert_type` 的 `"Promise" => ApiType::Outcome(Box::new(generic_argument(reference, 0)))` → `"Promise" => generic_argument(reference, 0)`（`Promise<T>` → 内层 `T`；`is_async` 另记）。② **DD9**：3 处 `ApiSymbol { … }` 字面量（`push_type` / `implicit_constructor` / 另一 `push_type` 臂）补 `throw: None` | C2；AC-7 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs` | ① **B（DD4）**：`schema_draft` 体内先算 `companions`（`owner.is_none() && kind == Function && !contract::is_constructor(&name)` → `naming::function_alias`），非 Function 循环加 `.filter(\|symbol\| !companions.contains(&symbol.name))`（丢类型保 op）；签名逐字不变。② **D2（DD5）**：新增私有 `fn entry_type(ty: &ApiType) -> String`；非 Function 循环里按 `kind == Type ∧ face == Type ∧ returns 非缺省`（`Unknown("")` / `Unknown("()")` 算缺省）分派：命中 → `format!("{{\n      {}\n    }}", entry_type(&symbol.returns))` 形态的 `$defs` 条目，未命中 → 原 `{"type": "object", "description": ""}`；`properties` 同名 `$ref` 镜像不动。③ **T（DD12）**：`draft_function` 见 `symbol.throw` 追加 `,\n        "throw": <json_type(throw)>`（与 `"async": true` 同款）；`json_type` 删 `ApiType::Outcome` 臂。④ **doc（DD16）**：`CommonRule` doc 同文；`protocol_key` doc（`Outcome` 例改泛指）；`COMMON_JSON` doc（映射规则资产描述改口）；`schema_draft` doc 补「类型条目走条目层小投影」与伴生名过滤两句 | C3；AC-3 / AC-4 / AC-6 / AC-7 / AC-8 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs` | ① **T（DD6）**：`visit_function_value_roots` 加第三根——`if let Some(throw) = function.get("throw") { visit_value(&format!("{pointer}.throw"), throw, protocol)?; }`（R1 / R2 / R4 共用入口）。② **T（DD6）**：`verify_class_members` 的 `x-constructor.x-function` 加 `throw` 禁项（与 `returns` / `async: true` 同款文案「构造没有错误通道」）。③ **doc**：`visit_function_value_roots` doc 改「只读 `params[].schema` 与 `returns` / `throw`」；`protocol_value_keys` / `value_allowlist` doc（规则表置空后现网零键，`outcome` 不再合法）；值位根表述补 `.throw`。**零改动**：`validate_schema` 签名、闸数九道、`visit_value` 下行口、`verify_entry_*` / 适用性表 / `verify_degraded_marks` | C4；AC-5 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/common.json` | 内容置 `{}`（一条 `Outcome` 规则退役）；文件保留（`include_str!` 仍可编） | C7；AC-7 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs` | ① **T（DD10）**：`op_function_type`——`returns` 文本后按 `op.signature.get("throw")` 拼 `Result<T, E>`（`T` 缺省 `()`；`E` 经 `value_type(schema, Position::Return, common)`）；`method_signature`——`throw` 存在时不出 `returns == "()"` 早退分支，出 `({params}) -> Result<(), E>`；`function_pointer` 经 `method_signature` 自动获得。② **doc（DD10）**：`common_type` doc 改（空表恒 `None`、两槽模板已原生硬编码）；`value_type` doc 去 `Outcome` 提及；`eq_able` doc 去 `Outcome` 例（改泛指映射规则）。**零改动**：`value_type` / `param_list` / `render` 签名 | C5；AC-6 / AC-7 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts.rs` | ① **T（DD10）**：`return_text` 读 `throw` → `{ ok: T } \| { err: E }`（`T` 缺省 `void`；`E` 经 `value_type(schema, Position::Return, scope)`）；`async` 外层 `Promise<…>` 既有规则保持；`function_type` 经 `return_text` 获同一形态（其 `common_type(function, …)` 整签名包装查表保留空转）。② **doc**：`common_type` doc 改（空表恒 `None`）。**零改动**：`value_type` / `parameter_list` / `nullable_breakdown` / `render` 签名 | C6；AC-6 / AC-7 |
| `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` | **生成物（C8；本相位已落盘）**：经 `archi_contract(action = "generate")` 重生成（`written` 恰 1 份、`conflicts = []`；`archi_resolve` 归属 `Backend.Core.Archi` via `generated`，落在模块覆盖内）——`ApiSymbol` 新增 `pub throw: Option<ApiType>`（`returns` 之后）与 `returns` / `throw` doc；`ApiType` 删 `Outcome` 变体（11 → 10）；`ApiSymbolKind::Type` / `SymbolFace` / `CommonRule` 的 doc 行随 schema description 同文；`ApiSymbol` / `ExportSurface` / `TypeDecl` 的 `Eq` derive 下降（可空 union 的 `eq_able` 既有机律，见 C8 注） | C8；AC-8；**MUST NOT 手改**（生成物唯一通道 = `archi_contract(generate)`）；实现批不再重刷（DD14） |
| `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust_test.rs` | **同批随动（既有断言）**：`Outcome` / `"Result"` 相关 3 处断言改写（Result 返回位拆分后不再产 `Outcome`）；`f_never(input: fn())` 的 `Unknown(raw)` 断言保持（`raw` 从 `?` 变 `fn()` 不冲突）；`ApiSymbol` 字面量 2 处补 `throw` | C9；AC-9 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/extract/mod_test.rs` | **同批随动（既有断言）**：`outcome 信封 → Outcome`（分支已删）；`Outcome` 短形；`ApiSymbol` 字面量 2 处补 `throw` | C9；AC-9 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/extract/ts_test.rs` | **同批随动（既有断言）**：`Promise<string> → Outcome(Str)` → `Promise<string> → Str`（`is_async`）；`ApiSymbol` 字面量 1 处补 `throw` | C9；AC-9 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs` | **同批随动（既有断言）**：`parse_common解析资产为协议名到语言槽位` / `资产键为协议名字而非小写承载键` / `meta携带映射表且与解析点同源`；`bootstrap的outcome草稿原样过写闸` / `bootstrap草稿值位三种形态`；`ApiSymbol` 字面量 2 处补 `throw` | C9；AC-9 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust_test.rs` | **同批随动（既有断言）**：`Outcome → Result<T, String>` 见证断言（改写为 `throw` 两槽）；`common_type按表展开且随表变化` / `common_type空表回落普通分派` / `渲染器产品面零硬编码映射串`；`映射规则字段（Outcome）` 的 `eq_able` 用例 | C9；AC-9 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts_test.rs` | **同批随动（既有断言）**：`Outcome 信封展开`；`common_type按表展开且随表变化` / `common_type空表回落普通分派` / `渲染器产品面零硬编码映射串` / `render值声明不套整签名包装`；`Outcome` 边界两处 | C9；AC-9 |
| `packages/desktop/src-tauri/crates/core/archi/tests/corpus/emit/**`（10 份 `*.golden`） | 经 `DESKTOP_GOLDEN_REWRITE=1 cargo test -p archi --test golden_test` 重录：仅头注释 `common.json@sha256:<12 位>` 摘要行随 `common.json` 置空变化（无 `outcome` 语料，渲染零其它变化）；**生成物 / 金样 MUST NOT 手改** | C9；AC-9 |

<!-- 零新增源文件（见上）。 -->

### 无归属

| 路径 | 原因 | 本批动作 |
|---|---|---|
| `packages/desktop/package.json` | 不在任何元素的 `path` 覆盖内（proposal 已记：`archi_resolve` 的 `matches[].element = null`，无主） | 实现相位 `version` `0.8.4` → `0.8.5`（唯一改动键）；`src-tauri/tauri.conf.json` `"../package.json"` 跟随、`src-tauri/Cargo.toml` 的 `version = "0.1.0"` MUST NOT 随动 |
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | 契约资产落点 `models/**` 不在任何元素 `path` 覆盖内 | **本相位已改（C8）**：`ApiType` 删 `Outcome` / `ApiSymbol` 加 `throw` 进 `required` / `ApiSymbolKind` · `SymbolFace` · `CommonRule` description 同文 / `ApiSymbol.returns` description 改口径（每笔写闸回「接口已校验」） |
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 同上 | **零改动**（全文已读：无 `outcome` / `Outcome` / `ApiType` / `ApiSymbol` / `SymbolFace` / `common` / `pub type` 命中） |
| `.dev-team/architecture/graph/model/*.toml` | 拓扑声明（模型声明目录）不在任何元素覆盖内 | 逐字不动（零 `archi_element` / `archi_relation`；拓扑零改动） |
| `openspec/specs/desktop-archi-api/spec.md` / `openspec/specs/desktop-archi-api-check/spec.md` | 能力基线（`openspec/specs/**` 不在任何元素覆盖内） | 归档时按 delta 合并（AC-8：rust.rs 职责行补 `type`、face 表行补「type 别名 `Type`」、`outcome` 相关处改 `throw` 口径）；实现批不手改主 spec |
| `openspec/changes/archi-rust-type-alias-extraction/**` | change 自己的文稿（默认 `exclude: openspec/**`） | 只读 / 本设计产物（`design.md` / `tasks.md`）+ AC-10 实测计数报告（`reports/`） |

### 禁止修改文件

proposal `### 禁止修改模块` 经 `archi_detail` 覆盖范围翻译（**全部零改动**；确需改动走待决问题，MUST NOT 静默纳入）：

| 模块（proposal） | 覆盖范围（模型 `path`） | 文件 |
|---|---|---|
| `Backend.Infra.ArchiRuntime` | `./packages/desktop/src-tauri/crates/infra/archi/` | 该目录下全部 10 个文件（`Cargo.toml`、`src/{api_artifacts.rs, api_artifacts_test.rs, lib.i.rs, lib.rs, lib_test.rs, report.rs, report_test.rs, runner.rs, runner_test.rs}`）——写盘单点 `write_artifacts` 与 drift runner 语义不变；其 `lib.i.rs` 的 `FileStem` 走 `<F>` 豁免零新报（读数为证）；其 `lib.i.rs` 头注释摘要 **stale 保持不动**（DD14 方案 ①，随迁移批刷新） |
| `Backend.Core.Foundation` | `./packages/desktop/src-tauri/crates/core/foundation/` | 该目录下全部 13 个文件（`Cargo.toml`、`src/{cancel.rs, cancel_test.rs, identity.rs, identity_test.rs, layout/mod.rs, layout/mod_test.rs, lib.i.rs, lib.rs, prune.rs, prune_test.rs, windows_name.rs, windows_name_test.rs}`）——`layout` 派生（契约目录 / 图模型目录）零改动 |
| `Desktop.Views.Architecture` | `./packages/desktop/src/views/architecture/` | 该目录下全部 57 个文件——契约面板 / 画布泛型消费，零前端改动（DTO 形状零变化、无新判据值、无新 `categories` 键） |
| `Backend.Core.Orchestration`（根元素） | `./packages/desktop/src-tauri/crates/core/orchestration/` | 该目录下全部 42 个文件（含九子元素文件；`Port` / `State` 文件在 proposal 单列为旁观、同样零改动）——op reexport 契约与模型声明零改动；其 15 份 `.i.rs` 摘要 stale 保持不动（DD14 方案 ①） |

### 公共函数 / API

> **本模块本次零契约面公共函数增量**：`Archi.schema.json` 在盘且非空（`properties` 45 键 = 9 op + 36 类型导出），本变更 9 个 op（`is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` / `load_config`）零增删、零签名变化（契约面改动全在类型面，见「类型定义」）。本表为空；crate 内面条目见「crate 内面改动（非契约面）」。

| 标识符 | 所在文件 | 新增 / 修改 | 完整签名 | 说明 | 契约处置 |
|---|---|---|---|---|---|
| —（空） | — | — | — | 9 个契约 op 逐字不变（`properties` 45 键零增删） | 契约面 op 零增量（`Archi.schema.json` 的 op 面零改动） |

### 类型定义

> 本表只登记与接口协议**同名 / 同类型**的契约面条目：5 行全部是 `Archi.schema.json` `$defs` 的同名条目（均在 `properties` 有同名 `$ref` 导出）。**结构改动两行（`ApiType` / `ApiSymbol`）已同批写进接口定义（本相位已落盘）；描述改动三行随同批 description 同文。**

| 类型名 | 所在文件 | 新增 / 修改 | 说明 | 契约处置 |
|---|---|---|---|---|
| `ApiType` | `crates/core/archi/src/api/extract/mod.rs`（真身）；`Archi.schema.json` `$defs.ApiType` + `lib.i.rs`（生成声明副本） | 修改 | 删 `Outcome(Box<ApiType>)` 变体（11 → 10）、`render` 删 `result<…>` 臂、`schema_type` 删 `outcome` 分支 | **同名 `$defs.ApiType`：本相位已删 `oneOf` 的 `Outcome` 分支**；`lib.i.rs` 已重生成（`ApiType` 枚举 `Outcome` 变体消失） |
| `ApiSymbol` | 同上（真身 `mod.rs`） | 修改 | 新增 `pub throw: Option<ApiType>`（`returns` 之后）；`returns` doc 改口径（兼别名 RHS / 错误面已拆 `throw`） | **同名 `$defs.ApiSymbol`：本相位已加 `throw`（`anyOf [$ref, null]`）并进 `required`**；`lib.i.rs` 已重生成（`pub throw: Option<ApiType>`；`ApiSymbol` / `ExportSurface` / `TypeDecl` 的 `Eq` derive 随之消失——可空 union 的既有机律，见 C8 注） |
| `ApiSymbolKind` | 同上 | 修改（仅描述） | `Type` doc 补 `type`：类型（struct / interface / class / type）（逐字文本见 DD16 附 ①） | 同名 `$defs.ApiSymbolKind.oneOf[0].description` 本相位已改；`lib.i.rs` doc 行随动 |
| `SymbolFace` | 同上 | 修改（仅描述） | Rust 判定句补「trait / type 别名 `Type`」 | 同名 `$defs.SymbolFace.description` 本相位已改；`lib.i.rs` doc 行随动 |
| `CommonRule` | `crates/core/archi/src/api/mod.rs`（真身） | 修改（仅描述） | 去 `Outcome` 指称；说明规则表本期置空（`{}`；机制与查表位保留） | 同名 `$defs.CommonRule.description` 本相位已改；`lib.i.rs` doc 行随动 |

### crate 内面改动（非契约面）

> **为何不入「公共函数 / API」与「类型定义」两表（原因）**：模型的「公共面」只看接口定义的 `properties` 键。`Backend.Core.Archi` 的接口定义在盘、可解析且非空（9 op / 36 类型导出 / 157 `$defs`）——下列条目的改动只发生在 **crate 内面**：既不是 `x-function` op，也不是 `properties.<k>` 导出的 `$defs` 具名类型 ⇒ 协议里没有可对齐的 op / 具名类型 ⇒ 在契约两表之外逐条登记。这是「协议 op 面零增量」，**不是**「接口面留白 / 无可用契约」——协议在盘且非空（类型面 5 行已在「类型定义」表并已同批落盘）。

**crate 内面函数（`pub` 且不在 `properties` 导出面）**

| 标识符 | 所在文件 | 改动 | 签名 | 说明 |
|---|---|---|---|---|
| `archi::api::extract::normalize_signature` | `crates/core/archi/src/api/extract/mod.rs` | 修改（签名不变） | `pub fn normalize_signature(symbol: &ApiSymbol) -> String` | 读 `throw`：有 → `fn(params) -> result<T, E>`；无 → 原形（DD11） |
| `archi::api::extract::signature_of` | 同上 | 修改（签名不变） | `pub fn signature_of(signature: &Value) -> String` | 契约侧读 `x-function.throw`（同短形 `result<T, E>`；DD11） |
| `archi::api::extract::schema_type` | 同上 | 修改（签名不变） | `pub fn schema_type(schema: &Value, position: Position) -> ApiType` | 删 `outcome` 分支（`outcome` 成表外键后在写闸先死）；判序余下不变 |
| `archi::api::schema::validate_schema` | `crates/core/archi/src/api/schema.rs` | 修改（行为；签名不变） | `pub fn validate_schema(fqn: &str, text: &str) -> Result<Contract, ApiError>` | ⑨ 值位根多第三根 `throw`；`x-constructor` 禁 `throw`；`protocol_value_keys()` 经空表归零 ⇒ `outcome` 成表外键 |
| `archi::api::schema::verify_defs` | 同上 | 修改（行为；签名不变） | `pub fn verify_defs(schema: &Value) -> Result<(), ApiError>` | 经 `verify_value_positions` → `visit_function_value_roots` 多 `throw` 根；`verify_class_members` 多一项构造器禁 `throw` |
| `archi::api::emit::rust::render` | `crates/core/archi/src/api/emit/rust.rs` | 修改（行为；签名不变） | `pub fn render(contract: &Contract, schema: &Value, meta: &ApiMeta, target: &EmitTarget, schemas: &BTreeMap<String, Value>) -> String` | `op_function_type` / `method_signature` / `function_pointer` 读 `throw` → `Result<T, E>`（原生硬编码两槽） |
| `archi::api::emit::ts::render` | `crates/core/archi/src/api/emit/ts.rs` | 修改（行为；签名不变） | `pub fn render(contract: &Contract, schema: &Value, meta: &ApiMeta, target: &EmitTarget, _schemas: &BTreeMap<String, Value>) -> String` | `return_text` 读 `throw` → `{ ok: T } \| { err: E }`；`function_type` 经其出线 |
| `archi::api::bootstrap` | `crates/core/archi/src/api/mod.rs` | 修改（行为；签名不变） | `pub fn bootstrap(root: &Path, element: &str) -> Result<BootstrapDrafts, ApiError>` | 草稿经 `schema_draft` 变：伴生名过滤 + 类型条目 `entry_type` 投影 + `throw` 写出（响应形状零变化） |

**crate 内面函数（私有接线面；登记落位与签名，防实现分叉）**

| 标识符 | 所在文件 | 新增 / 修改 | 签名 | 说明 |
|---|---|---|---|---|
| `walk_items` | `crates/core/archi/src/api/extract/rust.rs` | 修改（私有；签名不变） | `fn walk_items(items: &[syn::Item], module: &str, reachable: bool, in_test: bool, file: &str, descend_inline: bool, collected: &mut Collected)` | 增 `syn::Item::Type` 臂（push_type + `mark_declared_pub` + `returns` 回填）；`fn walk_items(` 字面恰 1 |
| `push_type` | 同上 | 修改（私有；+1 形参） | `fn push_type(vis: &syn::Visibility, ident: &syn::Ident, span: Span, kind: ApiSymbolKind, face: SymbolFace, reachable: bool, in_test: bool, file: &str, out: &mut Vec<ApiSymbol>) -> Option<usize>` | 第 4 形参 `face: SymbolFace`；体内 kind→face 映射删除；四调用点各传（Struct→`Both` / Trait→`Type` / Enum→`Both` / Type→`Type`） |
| `function_symbol_with` | 同上 | 修改（私有；签名不变） | `fn function_symbol_with(visibility: Visibility, sig: &syn::Signature, owner: Option<&str>, span: Span, file: &str) -> ApiSymbol` | 返回位外层 `Result<A, B>` 拆分 → `returns` / `throw`（DD8）；`ApiSymbol` 字面量补 `throw` |
| `convert_type`（rust） | 同上 | 修改（私有；签名不变） | `fn convert_type(ty: &syn::Type) -> ApiType` | 删 `"Result"` 分支（落 `Named("Result")`） |
| `quote_like` | 同上 | 修改（私有；签名不变） | `fn quote_like(ty: &syn::Type) -> String` | 增 `syn::Type::BareFn` 臂（DD3） |
| `convert_type`（ts） | `crates/core/archi/src/api/extract/ts.rs` | 修改（私有；签名不变） | `fn convert_type(ty: &TSType<'_>) -> ApiType` | `"Promise"` → `generic_argument(reference, 0)` |
| `schema_draft` | `crates/core/archi/src/api/mod.rs` | 修改（私有；签名不变） | `fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String` | 体内现算 `companions` 过滤 + 类型条目分派（`entry_type`）；字面恰 1 处 |
| `entry_type` | 同上 | 新增（私有） | `fn entry_type(ty: &ApiType) -> String` | 条目层小投影（DD5） |
| `draft_function` | 同上 | 修改（私有；签名不变） | `fn draft_function(symbol: &ApiSymbol) -> String` | 见 `symbol.throw` 写 `"throw": <json_type(throw)>` |
| `json_type` | 同上 | 修改（私有；签名不变） | `fn json_type(ty: &ApiType) -> String` | 删 `Outcome` 臂 |
| `visit_function_value_roots` | `crates/core/archi/src/api/schema.rs` | 修改（私有；签名不变） | `fn visit_function_value_roots(pointer: &str, function: &Map<String, Value>, protocol: &[String]) -> Result<(), ApiError>` | 加第三根 `throw`（与 `params[].schema` / `returns` 同根进 `visit_value`） |
| `verify_class_members` | 同上 | 修改（私有；签名不变） | `fn verify_class_members(name: &str, definition: &Map<String, Value>) -> Result<(), ApiError>` | `x-constructor.x-function` 加 `throw` 禁项（与 `returns` / `async: true` 同款） |
| `protocol_value_keys` | 同上 | 不改代码（doc 改） | `fn protocol_value_keys() -> Vec<String>` | 经 `meta().common` 派生 ⇒ 空表归零（`outcome` 表外键） |
| `op_function_type` | `crates/core/archi/src/api/emit/rust.rs` | 修改（私有；签名不变） | `fn op_function_type(op: &ContractOp, common: &BTreeMap<String, CommonRule>) -> String` | 读 `throw` → `Result<T, E>` |
| `method_signature` | 同上 | 修改（私有；签名不变） | `fn method_signature(function: &Value, common: &BTreeMap<String, CommonRule>) -> String` | 读 `throw` → `(params) -> Result<T, E>`（`T` 缺省 `()`） |
| `function_pointer` | 同上 | 不改代码（经 `method_signature`） | `fn function_pointer(function: &Value, common: &BTreeMap<String, CommonRule>) -> String` | `fn{method_signature}` 自动获得 |
| `common_type`（rust） | 同上 | 不改代码（doc 改） | `fn common_type(schema: &Value, position: Position, common: &BTreeMap<String, CommonRule>) -> Option<String>` | 空表恒 `None`（空转保留） |
| `value_type`（rust） | 同上 | 不改代码 | `fn value_type(schema: &Value, position: Position, common: &BTreeMap<String, CommonRule>) -> String` | `E` 走本函数取文本形 |
| `function_type`（ts） | `crates/core/archi/src/api/emit/ts.rs` | 修改（文档/空转；签名不变） | `fn function_type(function: &Value, scope: &Scope<'_>) -> String` | 经 `return_text` 出 `throw` 形态；整签名包装查表保留空转 |
| `return_text`（ts） | 同上 | 修改（私有；签名不变） | `fn return_text(function: &Value, scope: &Scope<'_>) -> String` | 读 `throw` → `{ ok: T } \| { err: E }`（`T` 缺省 `void`） |
| `common_type`（ts） | 同上 | 不改代码（doc 改） | `fn common_type(schema: &Value, position: Position, scope: &Scope<'_>) -> Option<String>` | 空表恒 `None`（空转保留） |

**crate 内面类型**

| 类型名 | 所在文件 | 改动 | 说明 |
|---|---|---|---|
| `ApiType`（`Outcome` 变体删除） | 见「类型定义」表 | 修改 | 契约面同名条目（同表登记） |
| `ApiSymbol`（`throw` 字段） | 见「类型定义」表 | 修改 | 契约面同名条目（同表登记） |

<!-- 配置：本变更不涉及配置键——`src-tauri/crates/core/config/config.schema.json`（KNOWN_KEYS / TestFramework）与工作区配置零改动；`.dev-team/architecture/config.json`（ignore / exclude）零改动（DD15：3 条新 apiUndeclared 债 MUST NOT 加 ignore）。 -->

## 数据模型 (Data Model)

**零持久化改动**（无库表 / 无文件格式变化）。本变更改变的是**契约词表**与**取数器模型**：

### 契约词表（`*.schema.json` 的 `$defs` 与 `x-function` 内层）

| 项 | 变更前 | 变更后 |
|---|---|---|
| `$defs.ApiType.oneOf` | 11 个 const 分支（含 `Outcome`：`` `Result<T, String>` / `{ ok } \| { err }` ``） | **10 个分支**（`Outcome` 删） |
| `$defs.ApiSymbol` 字段 | `returns` 后即 `is_async` | `returns` 后新增 `throw`（`{"anyOf":[{"$ref":"#/$defs/ApiType"},{"type":"null"}]}`）；`required` 同批加 `throw`（10 → 11 项） |
| `x-function` 内层键 | `params` / `returns` / `async` / `owner` / `description` / `mutates` | 新增 `throw`（值位 schema，与 `returns` 同级；`x-constructor` 禁；不入值位允许集） |
| `api/common.json` | `{"Outcome": {"rust": "Result<{}, String>", "typescript": "{ ok: {} } \| { err: string }", "degraded": "typescript", …}}` | `{}`（文件、`parse_common`、`meta.common`、`common_digest` 机制保留） |
| 值位允许集动态部分（`protocol_value_keys()`） | `["outcome"]` | **零键**（`outcome` 成表外键 `ApiError`） |
| 值位根 | R1 / R2 / R4 只读 `params[].schema` / `returns` | 增第三根 `throw`（同根同判） |
| 归一签名短形 | `Outcome` → `result<T>` | `throw` → `result<T, E>`（有 `throw`：`fn(params) -> result<T, E>`） |
| 渲染两槽 | 经 `common.json` 查表（`Outcome` → `Result<{}, String>` / `{ ok: {} } \| { err: string }`） | **原生硬编码**：Rust `Result<T, E>` / TS `{ ok: T } \| { err: E }`；`T` 缺省 → `Result<(), E>` / `{ ok: void } \| { err: E }` |

### 取数器模型（`api/extract` 的进程内类型）

| 项 | 变更前 | 变更后 |
|---|---|---|
| `ApiSymbolKind` / `SymbolFace` | `Type` 只装 struct（`Both`）；无 alias | `pub type X = …;` → `kind = Type`、`face = Type`（`push_type` 第 4 形参 `face` 显式给）；`kind → face` 不再单射 |
| `ApiType` | 11 变体（含 `Outcome(Box<ApiType>)`） | 10 变体（`Outcome` 删） |
| `ApiSymbol` | 无 `throw` | `throw: Option<ApiType>`（返回位 `Result<A, B>` 拆分 / 否则 `None`） |
| alias RHS | 丢弃 | 复用 `returns`（R1：`convert_type(&item_type.ty)`） |
| TS `Promise<T>` | `Outcome(T)` | 内层 `T`（`is_async` 另记） |
| Rust `Result<…>`（非返回位） | `Outcome(T)`（E 丢） | `Named("Result")` |

### 线面 / 进程间类型

- **零变化**：`ApiType` / `ApiSymbol` 是进程内类型、不进 DTO（`dto.rs` 零改动）⇒ `bindings.ts` / `bindings.zod.ts` 零 diff（`bindings:export` 零变化）。
- 生成物 `lib.i.rs` 的 `ApiSymbol.throw` 字段是本相位已落盘（C8）；生成物不产生 wire 面变化（声明副本）。

## 路由 / API 设计 (Route / API Design)

不涉及：本变更零 HTTP 端点、零 IPC 命令、零 agent 工具面改动（`archi_contract` 的 `bootstrap` 响应形状 `{ schema, doc }` 零变化、`archi_check` / `archi_drift` 报告形状零变化、`archi_api_check` / `archi_api_generate` 出参形状零变化）。

## 依赖 (Dependencies)

### 运行时依赖

- 无新增：`core/archi` 只用 `std` + 既有 `serde_json` / `serde` / `specta` / `syn` / `oxc` / `sha2`（`common_digest`）。
- 既有依赖用途不变：`syn`（AST 遍历——`Item::Type` 臂 / `Type::BareFn` 引号）、`oxc`（TS `Promise` 内层）、`serde_json::Value`（契约解析与草稿投影）。

### 构建 / 测试依赖

- `cargo test -p archi`（`api::extract::rust_test` / `api::extract::mod_test` / `api::extract::ts_test` / `api::mod_test` / `api::check_test` / `api::emit::*_test`）与 `cargo test -p archi --test golden_test`：既有断言随动后全绿（`validate_schema存量语料零回归` 为**红期接受的唯一红项**，8 份 `outcome` schema）。
- `DESKTOP_GOLDEN_REWRITE=1 cargo test -p archi --test golden_test`：重录 10 份语料 `.golden`（只应 diff 摘要行；人工确认）。
- `archi_contract(action = "generate")`：写生成物的唯一通道（本相位已用于 `lib.i.rs`；合入后红期不可用 → 随迁移批，见 DD14）。
- 无新增第三方依赖、无新 crate 依赖。

## 待决问题 (Open Questions)

- **Q1（已裁定，留痕）· 红期与生成物重刷的时点**：proposal 风险 1 的二选一 → **裁决 = 方案 ①**（DD14）：本批不重刷 25 份 `.i.rs` 头注释摘要（`common.json` 置空后 stale），**迁移批与 `archi_contract(generate)` 重刷同提交**；本批 MUST NOT 以「`api:check` 零 diff」为验收条件。语料金样可在本批重录。唯一已刷的 `.i.rs` 是本相位（contract 面改动）重生成的 `crates/core/archi/src/lib.i.rs`（摘要行未变）。
- **Q2（已裁定，留痕）· `Result<T>`（单参）返回位**：只拆「外层 `Result` ∧ 类型实参 ≥2」；**单参 `Result<T>` 不拆**——整型落 `Named("Result")`、`throw = None`（与非返回位同形，不静默丢错误面）。
- **Q3（说明，留痕）· `lib.i.rs` 的 `Eq` derive 下降**：`ApiSymbol.throw` 用 `anyOf [$ref, null]` 写法后，`eq_able` 对可空 union 判 `false` ⇒ 声明副本 `ApiSymbol` / `ExportSurface` / `TypeDecl` 的 derive 列表去 `Eq`（与既有 `PairFacts.declared` 同款）；手写真身 `api::extract::ApiSymbol` 仍 `Eq`。**不是缺陷、MUST NOT 为保 `Eq` 改契约写法**；`cargo check -p archi --tests` 与全部既有测试已实测全绿。
- **Q4（留痕）· proposal 接口面口径的显式修订**：proposal 的 api 列写「本相位不写 `.schema.json`——接口面留白 / 无可用契约（接口真相由实现相位定稿）」，与实测（`Archi.schema.json` 在盘且非空、受影响键都在 `properties` 导出面）不符；本相位按「契约与 design.md 一致」同批落盘契约改动并重生成 `lib.i.rs`（不是「接口面留白」——协议在盘且非空，只有 op 面零增量）。
- **Q5（备注）· 红期里 `apiUndeclared` 实测口径（AC-10）**：合入后全仓 `archi_check` 因 `load_contracts` 停摆（`CheckError::Config`）。3 条新 `apiUndeclared`（`Port` 一名三词 / `State` 的 `NodeKey` / `AgentRuntime` 的 `ResumeTranscript`，均 `warn`）的实测计数与名单以**取数面 + 判据单点**的针对性对拍取得（不改数据、不加 `ignore`），落 `reports/`。
- **Q6（已裁定，留痕）· 3 条既有 `apiUndeclared` 债**：接受留后（DD15）——warn 档、不进 `passed`；MUST NOT 补 `$defs`、MUST NOT 加 `config.json` `ignore`、本批不修。
- **Q7（已裁定，留痕）· 数据迁移批**：90 处 `outcome` 数据 + 74 处 `returns` 上挂的 `x-common: {"note":"错误面：…"}` 的挪位 / 去留归发布门槛后的独立批（AGENT.md「Release-gated file format changes」）；本批只交规则，MUST NOT 顺手迁数据。
- **Q8（备注）· 描述同文的落笔**：三处 description 已在 `Archi.schema.json` 落盘（DD16）；实现相位须把 `api/extract/mod.rs`（`ApiSymbolKind::Type` / `SymbolFace`）、`api/mod.rs`（`CommonRule`）的源码 doc 改成同文（join 后逐字相等，文本见 DD16）；若实现期调措辞须同批改 schema 并 `archi_contract(generate)` 重刷 `lib.i.rs`。
- **Q9（已记账的盲区，本批不动）**：`Item::Union`、关联类型（`TraitItem::Type` / `ImplItem::Type`）、`Item::Const` / `Static`；既有洞（两 op 的 PascalCase 相撞、`pub fn foo` 与 `pub struct foo` 同名 → 草稿重复 properties 键）；基线噪声（`undeclaredDependency` / `apiEntryMissing` / `docMissing` / `schemaMissing` 与 suppressed 条目）非本变更引入，不顺手补。
