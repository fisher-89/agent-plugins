# 提案：架构扫描 Rust 代码：识别 type 别名 · 草稿形状 · throw 错误通道

## 问题

**缺口一：`syn::Item::Type` 被静默丢弃**。`api/extract/rust.rs` 的 `walk_items` 只分派 Struct / Trait / Enum / Fn / Impl / Mod，`pub type X = …;` 落在 `_ => {}`；TS 抽取面已识别 `export type X = …`。后果三条：① 手写类型别名不在导出集——`Orchestration.Port` 的 3 个 future 别名、`Orchestration.State` 的 `NodeKey`、`AgentRuntime` 的 `ResumeTranscript` 无法被 `$defs` 表达，模型声明面的 `apiRelationMismatch` 存量抑制条目已多处置记「待取数器类型别名物化后回收」；② `.i.rs` 生成物的函数类型别名 `<F>`（`Backend.Core.Archi` 9 个 + `Backend.Infra.ArchiRuntime` 的 `FileStem`）对取数器不可见——`apiUndeclared` 的 `<F>` 豁免是一张**预付票**；③ bootstrap 草稿看不见别名，剪枝只能从 `pub fn` 反推。

**缺口二：草稿撞伴生名（A 落地后立刻成立）**。`schema_draft` 对非 Function 符号一律出 `$defs.<名>` + `properties.<名>.$ref` 镜像。`.i.rs` 接线的 `pub type IsIdentifier = fn(&str) -> bool;` 进符号集后，草稿同时出 `$defs.IsIdentifier` 与 `properties.is_identifier`；`verify_companions` 判伴生名 `IsIdentifier` 与声明名重名 ⇒ `ApiError`，破坏「草稿 MUST 直接过写闸」。

**缺口三：草稿的类型条目丢弃 RHS**。类型条目一律 `{"type":"object","description":""}`：别名 RHS（标量 / 容器 / 元组 / 泛型壳）被丢弃，草稿无法区分「真 object」与「待剪枝的别名」。

**缺口四：错误通道挤在值位信封 `outcome`**。`returns: {"outcome": X}` 经 `common.json` 的 `Outcome` 规则展开：错误类型不可写（恒 `String`）；`outcome` 是规则表派生的值位合法键（增删规则即改变写闸）；`ApiType::Outcome` 把错误面混进返回类型；TS 侧靠 `degraded: "typescript"` 记「Promise reject 不可表达」。全仓 179 个 op 中 90 个走 `outcome`（8 份 schema：Shell 67 / Archi 7 / Checks 7 / AgentRuntime 4 / Workflow 2 / Exec 1 / VcsRuntime 1 / Watch 1）。

## 提案

按已定稿 explore 的四块（A / B / D2 / T），实施顺序 **A + B → D2 → T**（A / B 先落，D2 避开 `Outcome` 相关分支等 T 删变体）：

1. **A · Rust `pub type` 抽取**：`walk_items` 增 `syn::Item::Type` 臂；`push_type` 增 `face: SymbolFace` 形参（四个调用点各传：Struct → `Both`、Trait → `Type`、Enum → `Both`、Type → `Type`），体内 `match kind` 的 face 映射删除——`kind` 是声明形态、`face` 是导出类型轴，两者正交；新臂必须补 `mark_declared_pub`（漏调 ⇒ 经 glob 边才出线的模块里 `pub type` 停在 `CrateOnly`）；alias RHS 复用 `returns`（`returns = convert_type(&item_type.ty)`，不新增 `ApiSymbol` 字段）；`quote_like` 补 `Type::BareFn`（`fn(&str) -> bool` 出真文本，不再落 `?`）。`extract_file` 与 `extract_crate` 共用 `walk_items`，一处分支两头生效；`resolve_aliases` / glob 后提升 / `is_type_symbol` / `<F>` 豁免全部零改动自动联动。
2. **B · bootstrap 草稿过滤伴生名**：`schema_draft` 在函数体内现算 `companions`（`owner` 空 ∧ `Function` ∧ `!is_constructor` → `naming::function_alias`，与写闸同源），非 Function 循环过滤掉同名条目——**丢类型保 op**（op 是主面：生成物里 `pub type Run = fn(…)` 与 `pub struct Run` 同模块会 `E0428`，写闸禁同名声明）。不能按 `.i.rs` 后缀一刀切（`.i.rs` 里有正牌 `$defs` 的 struct / enum），不能按 `Protocol` 后缀猜（本仓有 `CatalogProtocol` / `AgentProviderProtocol`）。`schema_draft` 签名 MUST NOT 变（断言字面恰 1 处）。
3. **D2 · 草稿类型条目按 RHS 投影**：识别 `kind == Type ∧ face == Type ∧ returns 非缺省`（`Unknown("")` / `Unknown("()")` 算缺省 → 原模板）；条目层小投影 `entry_type(ty)`——标量直投、`List` / `Map` 走条目层 `items` / `additionalProperties`（值位复用 `json_type`）、`Optional` 折平、`Named(name)` → `{"x-common":{"note":"待剪枝：类型别名 → <name>"}}`、`Unknown(raw)` → 既有「待剪枝：raw」注记。`List` 内层走值位（`$ref` 合法），条目层形状 ⊆ 允许集，草稿照旧可直接过写闸。
4. **T · `throw` 错误通道 + `outcome` 退役**：`x-function` 内层新增函数级键 `throw`（值是**值位 schema**，与 `returns` / `params` / `async` 同级），错误面不再进 `returns`；`visit_function_value_roots` 加第三根（R1 / R2 / R4 共用入口）；`x-constructor` 禁 `throw`（与 `returns` / `async: true` 同款）。同批退 `outcome`：`common.json` 内容置 `{}`（保留文件 + `parse_common` + `meta.common` 机制；`protocol_value_keys()` 归零 ⇒ `outcome` 变成值位表外键）；删 `ApiType::Outcome` 变体（11 → 10）、`schema_type` 的 `outcome` 分支、`rust.rs convert_type` 的 `"Result"` 分支（非返回位 `Result` 落 `Named("Result")`）；返回位拆外层 `Result<A, B>` → `returns = A`、`throw = Some(B)`；TS `Promise<T>` 映射内层 `T`（异步另由 `is_async` 记）；`ApiSymbol` 加 `throw: Option<ApiType>`（契约 `$defs.ApiSymbol` 进 `required`）；两槽模板搬进渲染器**原生硬编码**（Rust `Result<T, E>` / TS `{ ok: T } | { err: E }`，不经 common.json；`T` 缺省兜底 `Result<(), E>` / `{ ok: void } | { err: E }`）；归一签名短形 `result<T, E>`。

**明确不做**：`Item::Union`、关联类型（`TraitItem::Type` / `ImplItem::Type`）、`Item::Const` / `Static` 不动；3 条新 `apiUndeclared` 债不修（接受留后，见决策）；既有洞（两 op 的 PascalCase 相撞、`pub fn foo` 与 `pub struct foo` 同名 → 草稿重复 properties 键）留账不修；存量 8 份 schema 的 90 处 `outcome` 数据**不在本批迁**（发布门槛后的独立批）；产品代码里别的 `outcome` 语义（如 `RunOutcome` 一类词）不动。

## 决策

| 点 | 裁决 |
|---|---|
| kind 取值 | 复用 `ApiSymbolKind::Type`（不新增变体） |
| face 给法 | `push_type` 加 `face: SymbolFace` 形参（4 调用点各传）——kind↔face 不再单射（struct 与 alias 同占 `Type`） |
| alias RHS 带法 | **R1 复用 `returns`**（`Item::Type` 分支写 `returns = convert_type(&item_type.ty)`） |
| 草稿里类型条目形状 | **D2 = R1 + 条目层小投影**（`entry_type`） |
| 具名类型入口顶层 | `{"x-common": {"note": "待剪枝：类型别名 → <name>"}}`（不写 `type`）；`items` / `additionalProperties` 内照旧 `$ref`、内层复用 `json_type` |
| `throw` 键 | 键名 `throw`、带类型（值位 schema），在 `x-function` 内层与 `returns` / `params` / `async` 同级；**不是** Rust 关键字 |
| `outcome` 去留 | **同批退 `outcome`**（规则批改先行；数据迁移由发布后独立批做） |
| `ApiType::Outcome` | 删除变体（11 → 10） |
| 两槽模板 | **渲染器原生硬编码**（rust `Result<T, E>` / ts `{ ok: T } \| { err: E }`），不经 `common.json` |
| `ApiSymbol` 新字段 | `throw: Option<ApiType>`，进契约 `required`（`anyOf [$ref, null]` 写法） |
| 非返回位 `Result` | `Named("Result")`（删 `"Result"` 分支后自然落 `_ => Named(name)`） |
| TS `Promise<T>` | 映射内层 `T`（`generic_argument(reference, 0)`；async 另由 `is_async` 记） |
| `x-constructor` 的 `throw` | 禁（与 `returns` / `async: true` 同款） |
| TS 侧 degraded | 不记（`degraded: "typescript"` 随 Outcome 规则一起消失） |
| 归一签名短形 | `result<T, E>`（有 `throw` → `fn(params) -> result<T, E>`） |
| 发布→迁数据红期 | **接受**（合入后本仓 8 份 schema 写闸红 / 语料零回归测试红 / archi 门禁 error，直到迁完） |
| common.json 空掉后 | 保留空文件 + `parse_common` + `meta.common`（机制原样；内容改 `{}`） |
| `quote_like` 补 `Type::BareFn` | **补**（真签名可见，不再 `?`） |
| 3 条既有 `apiUndeclared` 债 | **接受留后**（warn 档、不进 `passed`；不补 schema `$defs`、不加 `config.json` `ignore`、不在本批修） |
| B 的冲突裁决 | **丢类型保 op**（静默丢弃——草稿无注释位） |

## 能力

既有能力全部为**修改**，无新增能力：

| 能力 | 类型 | 改动要点 |
|---|---|---|
| `desktop-archi-api` | 修改 | Rust 取数面识别 `pub type`（`SymbolFace::Type`、`quote_like` BareFn、返回位 Result 拆分、`Promise` 内层）；bootstrap 草稿过滤伴生名 + 类型条目按 RHS 投影 + `throw` 草稿；`x-function.throw` 值位根与两槽模板；`common.json` 置空、`ApiType::Outcome` 删除、`ApiSymbol.throw`；契约词汇与规格同步。delta：ADDED ×2（Rust 类型别名抽取 / `throw` 通道与 `outcome` 退役）+ MODIFIED ×4（关键字集、类型映射与错误面 / bootstrap 双草稿 / 类型的构造入口与静态方法 / 条目层与值位的键集封闭） |
| `desktop-archi-api-check` | 修改 | Rust `pub type` 进入导出集后 `apiUndeclared` 的新读数口径：`<F>` 豁免从预付票变生效（零新报）、三条手写别名新报（warn，接受留后）；判据求值 / 档位 / 词汇零改动。delta：ADDED ×1 |

不受影响（零改动，不列 delta）：`desktop-archi-agent`（`archi_contract` 的 `bootstrap` 响应形状零变化，草稿形态归 `desktop-archi-api`）、`desktop-archi-drift`、`desktop-archi-gate`（红期走既有 `ApiError → CheckError::Config` 映射）、`desktop-archi-contract-panel`、`desktop-archi-canvas`、`desktop-archi-model`、`desktop-ipc-type-bindings`（`ApiType` / `ApiSymbol` 是进程内类型不进 DTO，DTO 形状零变化、`bindings:export` 零 diff）、`desktop-corpus-regression`。

## 变更范围

**架构盘点（先于本段执行）**：explore 锚点经 `archi_resolve`（文件 → 元素）与 `archi_detail` 核对覆盖后，全部落在既有元素内、**零候选新模块**：

- `packages/desktop/src-tauri/crates/core/archi/src/api/{extract/rust.rs, extract/mod.rs, extract/ts.rs, mod.rs, schema.rs, check.rs, contract.rs, common.json, emit/rust.rs, emit/ts.rs}`、同 crate `lib.rs` / `lib.i.rs` → `Backend.Core.Archi`（`kind = package`，模型声明 `path = ./packages/desktop/src-tauri/crates/core/archi/`，`entry = packages/desktop/src-tauri/crates/core/archi/src/lib.rs`）
- `packages/desktop/src-tauri/crates/infra/archi/src/lib.i.rs` → `Backend.Infra.ArchiRuntime`（仅核对 `<F>` 豁免与生成物摘要，零改动）
- 8 份含 `outcome` 的契约数据（`.dev-team/architecture/models/**`，全部在盘）分属 `Backend.Core.Archi` / `Backend.Shell` / `Backend.Core.Checks` / `Backend.Core.Workflow` / `Backend.Infra.AgentRuntime` / `Backend.Infra.Exec` / `Backend.Infra.VcsRuntime` / `Backend.Infra.Watch`
- `packages/desktop/package.json` 无主（`archi_resolve` 的 `matches[].element = null`）：版本 patch +1 的纪律落点，不属任何元素，不入下表

**拓扑零改动**：本变更不新建元素、不新增 / 改动边（所有改动在元素内部；`Backend.Core.Archi → Backend.Core.Foundation` 既有边沿用）；写面不落 `archi_element` / `archi_relation`，模型声明文件逐字不动。`archi_check` 基线（本相位读数）：`status = warnings`、`passed = true`、`errors` / `apiErrors` / `structuralErrors` 空、`artifacts` 三列空；`undeclaredDependency` 28、`apiEntryMissing` 30、`docMissing` 23、`schemaMissing` 21 与全部 suppressed 均为改动前在案噪声，非本变更引入。

**生成物面**：25 份 `.i.rs` 头注释含 `common.json@sha256:` 摘要、语料金样同含该摘要——`common.json` 置空后摘要变，语料金样随本批重录；`.i.rs` 的重刷被红期阻塞（见风险 1），不逐模块列为涉及模块。

### 涉及模块

| 模块 FQN | 处理 | 预期 path | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Core.Archi` | 修改：Rust `pub type` 抽取、草稿伴生名过滤与条目层投影、`throw` 错误通道（值位根 / 渲染 / 草稿）、`common.json` 置空、自有契约资产与测试语料随动 | `./packages/desktop/src-tauri/crates/core/archi/`（模型声明值） | 沿用：零新增元素、零新增 / 改动边（改动全在元素内） | 无（既有 `Archi.md` 在案，本相位不更新） | 受影响键名：`ApiType`（`oneOf` 删 `Outcome` 变体，11 → 10）/ `ApiSymbol`（增 `throw: Option<ApiType>` 并进 `required`）/ `ApiSymbolKind` · `SymbolFace` · `CommonRule`（description 随源码 doc）；公共 ops 集合不变；`api/common.json` 规则表置 `{}`。**本相位不写 `.schema.json`——接口面留白 / 无可用契约**（接口真相由实现相位定稿） |
| `Backend.Shell` | 旁观（契约数据待迁·红期）：代码 / 契约零改动；其契约数据含 `outcome` 67 处，规则批改后写闸红 | `./packages/desktop/src-tauri/src/`（模型声明值） | 沿用 | 无 | 无（数据待迁：`outcome` 键退役受影响，迁移归发布后独立批） |
| `Backend.Core.Checks` | 旁观（契约数据待迁·红期）：同上，`outcome` 7 处 | `./packages/desktop/src-tauri/crates/core/checks/`（模型声明值） | 沿用 | 无 | 无（同上） |
| `Backend.Core.Workflow` | 旁观（契约数据待迁·红期）：同上，`outcome` 2 处 | `./packages/desktop/src-tauri/crates/core/workflow/`（模型声明值） | 沿用 | 无 | 无（同上） |
| `Backend.Infra.AgentRuntime` | 旁观（契约数据待迁·红期 + 判据读数）：代码 / 契约零改动；`outcome` 4 处；判据读数新增 1 条 `apiUndeclared`（warn，`ResumeTranscript`） | `./packages/desktop/src-tauri/crates/infra/agent/`（模型声明值） | 沿用 | 无 | 无（判据读数变化记入 `desktop-archi-api-check`） |
| `Backend.Infra.Exec` | 旁观（契约数据待迁·红期）：同上，`outcome` 1 处 | `./packages/desktop/src-tauri/crates/infra/exec/`（模型声明值） | 沿用 | 无 | 无（同上） |
| `Backend.Infra.VcsRuntime` | 旁观（契约数据待迁·红期）：同上，`outcome` 1 处 | `./packages/desktop/src-tauri/crates/infra/vcs/`（模型声明值） | 沿用 | 无 | 无（同上） |
| `Backend.Infra.Watch` | 旁观（契约数据待迁·红期）：同上，`outcome` 1 处 | `./packages/desktop/src-tauri/crates/infra/watch/`（模型声明值） | 沿用 | 无 | 无（同上） |
| `Backend.Core.Orchestration.Port` | 旁观（判据读数）：代码 / 契约零改动；3 个手写 `pub type` 进导出集 ⇒ 判据读数新增 1 条 `apiUndeclared`（warn，`BoxTurnFuture` / `BoxToolFuture` / `BoxDiffFuture`） | `./packages/desktop/src-tauri/crates/core/orchestration/src/port.rs`、`./packages/desktop/src-tauri/crates/core/orchestration/src/port_test.rs`（模型声明值） | 沿用 | 无 | 无（判据读数变化记入 `desktop-archi-api-check`） |
| `Backend.Core.Orchestration.State` | 旁观（判据读数）：代码 / 契约零改动；`NodeKey` 进导出集 ⇒ 判据读数新增 1 条 `apiUndeclared`（warn） | `./packages/desktop/src-tauri/crates/core/orchestration/src/state.rs`、`./packages/desktop/src-tauri/crates/core/orchestration/src/state_test.rs`（模型声明值） | 沿用 | 无 | 无（同上） |

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Infra.ArchiRuntime` | 写盘单点 `write_artifacts` 与 drift runner 语义不变；其 `lib.i.rs` 的 `FileStem` 走 `<F>` 豁免零新报（读数为证），无需要改代码或契约 |
| `Backend.Core.Foundation` | `layout` 派生（契约目录 / 图模型目录）零改动 |
| `Desktop.Views.Architecture` | 契约面板 / 画布泛型消费，零前端改动（DTO 形状零变化） |
| `Backend.Core.Orchestration`（根元素） | op reexport 契约与模型声明零改动（`Port` / `State` 是子元素，分别单列） |

## 验收标准

- **AC-1 A 抽取**：顶层 `pub type X = u8;` → `kind = ApiSymbolKind::Type`、`face = SymbolFace::Type`、`visibility = External`、`returns = ApiType::Int`、`line` 指向声明行；`pub(crate) type` → `CrateOnly`、私有 → 不入集、`#[cfg(test)] mod` 内 → `TestOnly`；文件子模块 `mod inner;` 内 `pub type` → `External`（私有 mod 对照 `CrateOnly`）；`pub use inner::Alias;`（Name 叶原地升级，符号恰 1 条）与 `pub use inner::Alias as B;`（Rename 叶克隆，两条在案）各生效；`#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;` 里 `pub type IsIdentifier = fn(&str) -> bool;` 经 `mark_declared_pub` 后提升为 `External`；`push_type` 第 4 形参 `face` 四调用点各传、体内 kind→face 映射删除。
- **AC-2 `quote_like` BareFn 与自证锚**：`fn(&str) -> bool` → `Unknown("fn(&str) -> bool")`；`fn()` → `Unknown("fn()")`；嵌套 `fn(&str) -> Option<u8>` → `Unknown("fn(&str) -> Option")`（深一层实参不求值，近似留痕如实断言）；既有 `f_never(input: fn())` 用例仍过；源码自证：`file: file.to_owned(),` 恰 2 处、`fn walk_items(` / `fn function_symbol(` 各恰 1 处、四个内部函数零 `pub fn` 升格、`Visibility::*` 合计恰 23、6 个退役词（含注释）零命中、`syn::parse_file` 恰 4 处、零 `regex` / `Regex`。
- **AC-3 B 草稿过滤**：临时元素入口 `#[path="lib.i.rs"] mod api_gen; pub use api_gen::*;` + `pub fn is_identifier() -> bool`、同级 `lib.i.rs` 写 `pub type IsIdentifier = fn() -> bool;` → 草稿无 `IsIdentifier` 且 `validate_schema(草稿)` 通过；同元素真类型 `pub struct Config;` 仍在 `$defs`；反例 `pub fn walk_run` + `pub struct WalkRun` → 草稿只留 op 且照样过写闸；过滤名单用 `naming::function_alias`（不手写 pascal）、不按 `.i.rs` / `Protocol` 后缀、不滤 `<C>Protocol` / `<C>Constructor`；`fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String` 字面恰 1 处。
- **AC-4 D2 草稿投影**：`entry_type` 投影逐项对齐（`u32` → `{"type":"integer"}`；`Vec<String>` → `{"type":"array","items":{"type":"string"}}`；`BTreeMap<String, u8>` → `{"type":"object","additionalProperties":{"type":"integer"}}`；`Vec<Mode>` → items `$ref`；元组 `NodeKey` → note「待剪枝：(String, u32, …)」；`Pin<Box<…>>` → note「类型别名 → Pin」；`Arc<…>` → note「类型别名 → Arc」）；识别条件 `kind == Type ∧ face == Type ∧ returns 非缺省`（`Unknown("")` / `Unknown("()")` 缺省回落原模板）；TS interface / type alias 不入投影；产出条目 ⊆ 条目层允许集，草稿过写闸；`extract::extract_element(` 调用点恰 2 处不动。
- **AC-5 T 形状与值位根**：模块 op / `$defs` 方法 / 静态方法写 `throw` 过写闸；`throw` 挂进值位根（`allOf` 等非法形态写进 `throw` 内 → `ApiError` 且 pointer 点名）；`x-constructor` 的 `x-function` 带 `throw` → `ApiError`（与 `returns` / `async: true` 同款）；`throw` 不是值位允许集里的键（写进参数 schema 等值位即表外键 `ApiError`）。
- **AC-6 T 渲染与草稿**：`.i.rs` 三处（`op_function_type` / `method_signature` / `function_pointer`）出 `Result<T, E>`（E 经 `value_type`）；`.i.ts` 两处（`return_text` / `function_type` 读 `throw`）出 `{ ok: T } | { err: E }`；`T` 缺省 → Rust `Result<(), E>` / TS `{ ok: void } | { err: E }`；两槽模板原生硬编码（源码零 `common.json` 展开）、`common_type` 保留空转（空表恒 `None`）；`draft_function` 见 `throw` 写 `"throw": <json_type(throw)>`（与 `"async": true` 同款）；`json_type` 删 `Outcome` 臂。
- **AC-7 T 模型与通道退役**：`ApiType` 删 `Outcome`（11 → 10）、`render` 的 `result<…>` 臂删除；`schema_type` 删 `outcome` 分支；`rust.rs convert_type` 删 `"Result"` 分支 ⇒ 非返回位 `Result<…>` 落 `Named("Result")`；返回位外层 `Result<A, B>` → `returns = convert_type(A)`、`throw = Some(convert_type(B))`；`ts.rs` `"Promise"` 分支直取 `generic_argument(reference, 0)`；`ApiSymbol` 加 `throw: Option<ApiType>`（契约 `$defs.ApiSymbol` 加 `throw` 进 `required`，全部 `ApiSymbol { … }` 字面量同批补字段）；`api/common.json` 置 `{}`、`protocol_value_keys()` 归零、`outcome` 键从此 `ApiError`；`normalize_signature` / `signature_of` 有 `throw` → `fn(params) -> result<T, E>`。
- **AC-8 契约与文档同步**：`Backend.Core.Archi` 契约资产 `$defs.ApiType.oneOf` 删 `Outcome`、`$defs.ApiSymbol` 加 `throw`、`$defs.ApiSymbolKind` / `SymbolFace` / `CommonRule` 描述与源码 doc 同文；源码 doc：`api/extract/rust.rs` 抽取面段补 `pub type → 类型（face = Type）`、`api/extract/mod.rs` 的 `ApiSymbolKind::Type` / `SymbolFace` doc 增补；归档后 `openspec/specs/desktop-archi-api/spec.md` 的 rust.rs 职责行补 `type`、face 表行补「type 别名 `Type`」、`outcome` 相关处改 `throw` 口径；`packages/desktop/package.json` `version` 相对落地时 `HEAD` +1 patch（`tauri.conf.json` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动）。
- **AC-9 语料与红期**：`cargo test -p archi` 的 `api::extract::rust_test` / `api::mod_test` / `api::check_test` / `api::emit::*_test` 绿（explore §7.4 列出的待改写测试逐条改写：`parse_common解析资产为协议名到语言槽位` / `资产键为协议名字而非小写承载键` / `meta携带映射表且与解析点同源` / `bootstrap的outcome草稿原样过写闸` / `bootstrap草稿值位三种形态` / `render值声明不套整签名包装` / `common_type按表展开且随表变化` / `common_type空表回落普通分派` / ts `Promise<string>` 两处 / `渲染器产品面零硬编码映射串` ×2）；`tests/golden_test.rs` 语料金样随 `common.json` 摘要重录（`DESKTOP_GOLDEN_REWRITE=1` + 人工确认）；`schema_test` 的 `validate_schema存量语料零回归` 因 8 份 `outcome` schema 红——**红期接受**（Q8），不得以改数据 / 加 `ignore` 消红；合入后 `load_contracts` 停摆、`archi check` 门禁 error（`CheckError::Config`），直到迁移批完成。
- **AC-10 读数与卫生**：`apiUndeclared` 新增恰 3 条（`Backend.Core.Orchestration.Port` 一条含 3 名、`Backend.Core.Orchestration.State` 的 `NodeKey`、`Backend.Infra.AgentRuntime` 的 `ResumeTranscript`），均 warn、不进 `passed`；`Backend.Core.Archi` 9 个 `<F>` 与 `Backend.Infra.ArchiRuntime` 的 `FileStem` 经豁免零新报、`apiMissing` 零变化；不补 schema `$defs`、不加 `config.json` `ignore`，实测计数写入 `reports/`；`archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors`，`artifacts` 三列保持空；模型声明文件逐字不动；生成物 MUST NOT 手改（重刷时点见风险 1）。

## 风险

- **红期与生成物重刷相抵（explore §7.2 与 §7.3 的张力，须实现 / 测试相位钉死）**：§7.2 列「25 `.i.rs` + 12 `.golden` 重生成」，§7.3 已裁决合入后 8 份 schema 写闸红、`load_contracts` 停摆——停摆期间 `workspace_render` / `api:export` 必然 `Err`，25 份 `.i.rs`（头注释含 `common.json@sha256:` 摘要）与含 `outcome` 的 `.i.ts` 实际上只能在数据迁移完成后重刷。实现 / 测试相位 MUST 明确重刷时点（随迁移批），MUST NOT 以「本批 `api:check` 零 diff」为验收条件；语料金样（`tests/corpus/**`，无 `outcome`）可在本批重录。方案二选一须显式落纸：① 接受 `.i.rs` 摘要 stale 直到迁移批；② 迁移批与重刷同提交——无论哪种，MUST NOT 手改生成物。
- **3 条新 `apiUndeclared` 债（已裁决接受留后）**：`Port` 3 个 future 别名 / `State` 的 `NodeKey` / `AgentRuntime` 的 `ResumeTranscript` 落地即报（warn 档、不进 `passed`）。不补 schema `$defs`、不加 `ignore`；实现期若有人试图用 `ignore` 或补空 `$defs` 消红，即违裁决。
- **源码自证硬约束（改 `rust.rs` / `mod.rs` 前必看，explore §4.3）**：`file: file.to_owned(),` 恰 2 处（不得单开第三份 `ApiSymbol` 字面量 / `push_alias`）；`fn walk_items(` / `fn function_symbol(` 各恰 1 处且四个内部函数保持私有；`Visibility::*` 合计恰 23（新臂内不得写 `Visibility::` 字面量）；6 个退役词（含注释）零命中；`syn::parse_file` 恰 4 处、零正则；`fn schema_draft(fqn: &str, symbols: &[ApiSymbol]) -> String` 字面恰 1 处（B 不改签名）；`extract::extract_element(` 恰 2 处（逐字实参）——不动。
- **`quote_like` BareFn 的近似**：`quote_like` 只认 Path / Reference / Tuple / Slice / BareFn——`fn(&str) -> Option<u8>` 的返回位实参不求值 ⇒ 原文 `fn(&str) -> Option`。这是近似留痕（如实断言），MUST NOT 被读成完整签名。
- **B 的冲突裁决与残余洞**：同元素既有 `pub type Run` 又有 `pub struct Run` 时草稿**丢类型保 op**（静默丢弃，草稿无注释位）；写闸本就禁同名声明（生成物 `E0428`）。未修的两处既有洞（两 op 的 PascalCase 相撞、`pub fn foo` 与 `pub struct foo` 同名 → 草稿重复 properties 键）留账，本批 MUST NOT 顺带扩围。
- **`Result<T>`（单参）的边界**：返回位拆分只认外层 `Result<A, B>`；`Result<T>` 缺 B 的形态「现网无此形态、实施时定」——实现相位须明确其落法（`Named("Result")` 或 `throw` 缺省）并在测试固化；MUST NOT 静默丢错误面。
- **`ApiSymbol.throw` 进 `required` 的连锁**：`$defs.ApiSymbol` 加必填键后，全部 `ApiSymbol { … }` 构造点（产品 1 处 + 夹具若干）须同批补字段（编译器指路）；漏补即编不过（预期内），但测试语料的机械补值面可能被低估。
- **`throw` 的两面性（内层自由形状 × 值位根）**：`throw` 是 `x-function` 内层键（闸不对内层做未知键校验），但其值是**值位根**；实现相位 MUST NOT 只加渲染不加 `visit_function_value_roots` 第三根（否则 `throw` 内写 `allOf` / 表外键无人校验）。
- **TS `Promise<T>` 与 `is_async` 并存**：`Promise<T>` 映射内层 T 后异步性只由 `is_async`（`async` 键）表达；两种非对齐形态（不写 `async` 的 `Promise` / 写 `async` 的非 `Promise`）现网都在，本批不做新校验（既有行为），记录为口径而非判据。
- **迁移批的遗留工作量**：90 处 `outcome` 数据 + 74 处 `returns` 上挂的 `x-common: {"note":"错误面：…"}` 的挪位 / 去留，归发布门槛后的独立批（AGENT.md「Release-gated file format changes」）；本批只交规则，MUST NOT 顺手迁数据。
- **已记账的盲区（本批不动）**：`Item::Union`、`TraitItem::Type` / `ImplItem::Type` 关联类型、`Item::Const` / `Static`（值面不在线）；既有基线噪声（`undeclaredDependency` / `apiEntryMissing` / `docMissing` / `schemaMissing` 与 suppressed 条目）非本变更引入，不顺手补。
