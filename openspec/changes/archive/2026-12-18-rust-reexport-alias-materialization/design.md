# 设计: rust-reexport-alias-materialization

> 依据 `proposal.md`（AC-1–AC-10）与五份能力 delta（`desktop-archi-api` / `desktop-archi-api-check` / `desktop-archi-agent` / `desktop-archi-canvas` / `desktop-ipc-type-bindings`）。三块规则能力 + 一块展示面；判据语义零改动、拓扑零改动、零新增元素 / 零新增边。
>
> **本相位已落的写面**（按「接口定义 + 生成物同批，生成物 MUST 用 `archi_contract(action = "generate")` 刷新」）：
> - `.dev-team/architecture/models/Backend/Core/Archi.schema.json`：`$defs.ArchiReexportAlias` 新增；`$defs.ArchiInterfaceAsset.reexportedAs`（声明序在 `abstract` 之后）+ `required` + `ops` 描述与类型描述更新；`$defs.OpReexport` 新增 + `$defs.Contract.op_reexports` / `$defs.ContractOp.reexport` 镜像；`$defs.ArchiApiFindingKind.apiRefMissing` 描述补射程句；
> - `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`：由 `archi_contract(action = "generate")` 按上条再生（**非手改**；`cargo check -p archi --all-targets` 通过）；
> - `archi_check` 复读：`errors` / `apiErrors` / `structuralErrors` 空，`artifacts` 三列（`mismatched` / `orphaned` / `missing`）全空，`warnings` / `apiWarnings` / `modelWarnings` / `suppressed` 与基线同数（`undeclaredDependency` 28 / `apiEntryMissing` 30 / `docMissing` 24 / `schemaMissing` 22 / `apiWithoutPath` 6 / `suppressed` 31）。
>
> 实现相位接手：`dto.rs` 手写类型与 `lib.i.rs` 生成声明对齐（`ArchiReexportAlias`、`ArchiInterfaceAsset.reexported_as`、`Contract` / `ContractOp` / `OpReexport` 手写体），`bindings:export` 再生两绑定产物，再有其余源改动。

## 与 proposal 的对齐说明

| 项 | proposal | 模型读数（`archi_detail` / `archi_resolve`） | 处置 |
|---|---|---|---|
| `Backend.Core.Archi` | 修改；`path = ./packages/desktop/src-tauri/crates/core/archi/` | `kind = package`、`entry = packages/desktop/src-tauri/crates/core/archi/src/lib.rs`、覆盖同值 | 一致，入变更清单（模块组 1） |
| `Backend.Infra.AgentRuntime` | 修改；`path = ./packages/desktop/src-tauri/crates/infra/agent/` | `kind = package`、`entry = packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`、覆盖同值 | 一致，入变更清单（模块组 2） |
| `Desktop.Views.Architecture` | 修改；`path = ./packages/desktop/src/views/architecture/` | `kind = module`、**`entry` 未声明**（`absence = undeclared`）、覆盖同值 | 一致，入变更清单（模块组 3）；入口字段不编造、不按语言约定推定 |
| （新增）`Desktop.Views.Changes` | **未列** `### 涉及模块`，也未列 `### 禁止修改模块` | `archi_resolve` 读数：`packages/desktop/src/views/changes/change-detail-view.test.tsx` 的 `element = Desktop.Views.Changes`（`kind = module`、`path = ./packages/desktop/src/views/changes/`、**`entry` 未声明**、`api = declared` 且 `.schema.json` 不在盘、`doc` 不在盘） | **以模型归属补分组**（模块组 4）：该文件 `interfaceAsset(): ArchiInterfaceAsset` 夹具因 `ArchiInterfaceAsset` 新增**必填**字段 `reexportedAs` 而 TS 编译必红（TS2741），属 AC-8 的机械随动，不是新行为、不是新测试用例。显式登记，不静默扩大范围 |
| `Desktop.GeneratedBindings` | 修改；`path = ./packages/desktop/src/types/generated/` | `kind = module`、`entry = "none"`、`api = none` | 一致，入变更清单（模块组 5） |
| （新增）`Desktop` | **未列** `### 涉及模块`，也未列 `### 禁止修改模块` | `archi_resolve` 读数：`packages/desktop/src/app.test.tsx` 与 `packages/desktop/src/lib/ipc-contract.test.ts` 的 `element = Desktop`（`path = ./packages/desktop/src/` 最长前缀，不在任何子元素覆盖内） | **以模型归属重分组**（模块组 6）：两处测试夹具 / 键序断言因 `ArchiInterfaceAsset` 新增**必填**字段而 TS 编译必红，属 AC-8 的机械随动，不是新行为、不是新测试用例。显式登记，不静默扩大范围 |
| `Backend.Core.Orchestration` / `Backend.Infra.ArchiRuntime` / `Backend.Shell` | `### 禁止修改模块` | 覆盖范围见「禁止修改文件」 | `Backend.Core.Orchestration` / `Backend.Infra.ArchiRuntime` 翻译为文件，MUST NOT 进变更清单；`Backend.Shell` 经 **Q1 裁决 (A)**：`bindings/mod_test.rs` 立为 AC-8 的唯一窄例外（从「禁止修改文件」排除、以模型归属入变更清单——模块组 7 `Backend.Shell`），其余 49 文件仍禁改 |
| 模块文档（`Archi.md` / `AgentRuntime.md` / `Views/Architecture.md`） | `doc`：无 / 不在本相位更新 | 三份在盘且与本次规则变更无冲突段落（`Archi.md` 中两处「再导出」讲的是 `drift::report` 对 `$defs` 生成类型的 crate 根遮罩，与 op reexport 词汇无关） | **零 diff**（proposal `doc` 列明写不改） |
| 接口定义写入时机 | `api` 列写「接口定义形状由实现相位落 `.schema.json`，本相位不写」 | 本相位规程：「接口定义与模块文档同批写完，生成物调 `archi_contract(action = "generate")` 刷新」「`design.md` 的新增 / 修改类型条目必须同批写进接口定义」 | 本相位**已落** `Archi.schema.json` 的接口面增量并刷新 `lib.i.rs`（见文首）；实现相位只补手写层与再生绑定。差异记录在待决问题 Q2 |

**接口面处置四态**（逐模块，防「各说一套」）：

| 模块 | 接口定义 | 处置 |
|---|---|---|
| `Backend.Core.Archi` | `Archi.schema.json` | **本相位已落**：`$defs.ArchiReexportAlias`、`$defs.ArchiInterfaceAsset.reexportedAs`、`$defs.OpReexport`、`$defs.Contract.op_reexports`、`$defs.ContractOp.reexport`、`ops` 与 `ArchiApiFindingKind.apiRefMissing` 描述句；`properties` 45 键零增删（9 op + 36 类型导出不变） |
| `Backend.Infra.AgentRuntime` | `AgentRuntime.schema.json` | **零 diff**：`archi_detail` 是 agent 工具，不进该 schema 的 op 键面（`archi_detail` 响应形状由 `dto::ArchiModuleDetail` 承载，归 `Backend.Core.Archi` 的契约）；本次读面增量（`ops` 扩面 + `reexportedAs`）在其接口面上**接口面留白 / 无可用契约** |
| `Desktop.Views.Architecture` | `Views/Architecture.schema.json` | **零 diff**：`api = declared` 且 schema 留白在案（空 `$defs` / 空 `properties`），本相位维持留白——本模块的公共导出面**接口面留白 / 无可用契约**（原因：前端视图无跨元素契约面，历史留白；本变更不补） |
| `Desktop.Views.Changes` | 无（`.schema.json` 不在盘；`api = declared`） | 历史缺失（schema 不在盘），本变更不补——**接口面留白 / 无可用契约**；本模块只有测试夹具编译随动，无接口面增量 |
| `Desktop.GeneratedBindings` | 无（`api = none`） | 出线 DTO 面随 DTO 类型自动再生；无接口定义可写 |
| `Backend.Shell` | 无（`.schema.json` 不在盘；`api = declared`） | 本变更只改其测试文件 `bindings/mod_test.rs` 的清单 / 字段断言（Q1 裁决 (A) 的唯一窄例外）；无接口面增量——接口面留白 / 无可用契约 |

## 验收标准回应（AC-1–AC-10）

| AC | 回应落点（设计 / 文件 / 任务） |
|---|---|
| AC-1 取数器物化 | DD1–DD5 + `api/extract/rust.rs`：模块路径表（child = 父 + `mod` ident，内联 / `mod op;` / `#[path]` 同一拼法）、`UseFact` + `resolve_aliases`（路径归一 / 最长前缀 / exports 命中 / 不动点 + visited / 三判定 visibility / 失败静默）、边界名字表（DD5）；`walk_items(descend_inline)` 清内联 mod 双递归 ⇒ 钉点 `inner.len() == 2 → 1`（`rust_test.rs` 同批）；五种形态与别名链 / `super::` / `self::` / 前导 `::` 的用例归测试相位 |
| AC-2 契约反证 | `apiMissing` 语义零改动；op reexport 键经 `Contract::from_schema` 进 `contract.ops`（DD8）⇒ 声明 `properties.ask_validate` = op 指针后该键零 `apiMissing`；`validate` 仍缺（不按名撞运）；正反 fixture 归测试相位 |
| AC-3 op 指针写闸 | DD7：`verify_shape` 的 op 指针分支（`op_reexport_fragment` + `is_identifier`）+ 构造器名拒收（专用文案点名别名与出路）+ 三形态出路文案；fragment 非法 / 本地 `#/properties/...` / 前缀不逐字（`verify_ref_prefix` 自动覆盖）/ `$defs` 条目或值位（既有 `is_external_ref` / `walk_refs` 自动拒） |
| AC-4 生成物 | DD9：`.i.rs` `pub type <F> = <module_path>::<目标 op PascalCase>;` + witness 不变；`.i.ts` `export type { <目标 op PascalCase> as <F> } from '<specifier>';`；查表缺席只出 `// 透传自` 注释（不 panic、不产半截语句）；同 element（`target_fqn == contract.fqn`）退化常规 `op_function_type` / `function_type` 形态 |
| AC-5 判据零改动对拍 | 判据词汇 / 档位 / 求值序 / 报告结构零改动（`drift/report.rs` 仅 `ApiRefMissing` 文档句）；唯一射程变化 = `apiRefMissing` 扩 `properties` 层外部 op 指针 + 目标类别须 Function（DD13）；`apiUndeclared` 名字去重（DD13）；本仓 `apiRelationMismatch` / `apiMissing` 读数不新增（任务 Step 12 对拍）；D3 三条 `apiUndeclared` warn 留档（不改模型 / 导出代码） |
| AC-6 接口面展示 | DD10 / DD11 / DD14 / DD15：`dto::interface_asset` 的 `ops` 扩到 `∨ is_op_reexport`；`reexportedAs` 父链一跳（`api::reexport_aliases_of`）；公共面 function 组读 `asset.ops` 自动含 op reexport 条目；行内徽章 `再导出 → <element>.<alias>`；抽屉 `function-ref` 顺 `$ref` 读子 schema + `透传自 <target>`（读不到 `透传引用 <target>`）；被引用页签别名可点（`onFocus`，零新 invoke）；`surface-usage.ts` / `surface-items.ts` 零改动 |
| AC-7 知识面与出路句 | DD12：`archi-knowledge.md` 追加两句（575 B；预期 9004 / 9193，门限 9020 / 9209 与派生段 189 B 不动）；`check.rs::remedies` Rust `missing_functions` 出路句追加 `pub use <mod>::<原> as <别名>;` 句（DD13；`check_test.rs` 文案断言归测试相位，既有分句逐字保留） |
| AC-8 DTO / 绑定 | `dto.rs` 新 `ArchiReexportAlias` + `ArchiInterfaceAsset.reexported_as`（DD11）+ `lib.i.rs` 声明副本（本相位已生成）+ `bindings:export` 再生 `bindings.ts` / `bindings.zod.ts`；`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 零变化；`bindings/mod_test.rs`（**Q1 已裁决 (A)**：`Backend.Shell` 唯一窄例外，入变更清单模块组 7）：`DTO_TYPES` 按字典序插入 `ArchiReexportAlias`（`ArchiModuleDetail` 与 `ArchiRelation` 之间）+ `ARCHI_DTO_TYPES: [&str; 25] → [&str; 26]` 同位置插入 + `DTO_TYPES.len()` `120 → 121` + `:2291` 九键断言改十键（补 `"reexportedAs"`，序在 `"abstract"` 之后）；前端 8 个必红夹具随必填字段（模块组 3 五个 / 组 4 一个 / 组 6 两个，同批补 `reexportedAs: []`） |
| AC-9 版本纪律 | 配置表：`packages/desktop/package.json` `version` `0.7.97` → `0.7.98`；`tauri.conf.json` 跟随 `"../package.json"`（字节不变）；`src-tauri/Cargo.toml` `version = "0.1.0"` 不动 |
| AC-10 架构模型零改动 | 拓扑零改动：零 `archi_element` / `archi_relation` 调用，`graph/model/*.toml` 逐字不动；契约资产本相位已落且 `archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors`、`artifacts` 三列全空（基线复读：28 / 30 / 24 / 22 / 6 / 31 与 suppressed 31 同数） |

<!-- 测试策略 / 测试架构 / 单元测试 / 集成测试：由独立测试相位承接，本设计不写。 -->

## 架构组件 (Architecture Components)

| 组件 | 职责 | 文件位置 | 依赖 | 技术 |
|---|---|---|---|---|
| C1 Rust 取数器 | 模块路径表 + `UseFact` 采集 + `resolve_aliases` 物化 + 边界名字表 + `descend_inline` 清内联 mod 双递归 | `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust.rs` | `syn`（既有）、`Collected` 累加面 | syn AST walk（零正则）；`BTreeMap` 排序表 |
| C2 契约写闸 | `properties.<k>.$ref` 第三形态（op 指针）判定 + 构造器名拒收 + 三形态出路文案 | `.../archi/src/api/schema.rs` | `contract::op_reexport_fragment` / `is_constructor` | 纯 JSON 结构判（`serde_json::Value`） |
| C3 Contract 投影与 predicate 单点 | `OpReexport` / `Contract.op_reexports` / `ContractOp.reexport`；`from_schema` 分流；`is_op_reexport` 单点；`naming` 伴生名收集排除 | `.../archi/src/api/contract.rs`、`.../archi/src/api/naming.rs` | `reexport_target` / `ref_name` / `is_identifier` | 纯投影（零失败面） |
| C4 判据射程 | `cross_file_refs` 扩 `properties` 层外部 `$ref`；`ref_problem` 类别判（op 指针要求 Function）；`undeclared` 去重；`remedies` Rust 出路句追加 | `.../archi/src/api/check.rs`、`.../archi/src/drift/report.rs`（仅 `ApiRefMissing` 文档句） | C3 predicate、`ExportKind` | 判据语义零改动 |
| C5 契约装配与渲染 | `module_refs` 目标来源加 `op_reexports.target_fqn`；两渲染器 op 段对 reexport op 分支（透传 / 同 element 退化 / 注释降级） | `.../archi/src/api/mod.rs`、`.../archi/src/api/emit/rust.rs`、`.../archi/src/api/emit/ts.rs` | C3、既有 `ModuleRef` 查表 | 文本渲染（查表单点，渲染期零二次形态判） |
| C6 接口摘要与父链别名 | `reexport_aliases_of`（父链一跳别名）+ `interface_asset` 别名入参与 `ops` 收集扩面 | `.../archi/src/api/mod.rs`、`.../archi/src/dto.rs` | C3 predicate、`paths::schema_path` / `ref_target` | 直接读盘 JSON（仅祖先链，零 `load_contracts`、零全仓扫描） |
| C7 知识骨架 | 「三资产分工」段补两句 reexport 形态；体量四数同批重冻 | `packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md`（`include_str!` 内嵌） | 无 | 静态文本 + 字节锚测试 |
| C8 架构页公共面展示 | 行内再导出徽章；抽屉 `function-ref` 顺 `$ref` 读子 schema；被引用页签别名可点；`interfaceItemDetail` 第三态 | `packages/desktop/src/views/architecture/lib/interface-detail.ts`、`.../components/dashboard/api-item-drawer.tsx`、`.../components/dashboard/api-panel.tsx` | `@/types/generated/bindings`（`ArchiReexportAlias`）、既有 `useFileText`（`read_file`） | React + TS；零新 invoke |
| C9 出线绑定与 DTO 清单 | `bindings:export` 再生两产物；前端测试夹具 / 键序断言随必填字段；`bindings/mod_test.rs` 清单 +1 与 `:2291` 十键断言（**Q1 裁决 (A) 窄例外，模块组 7 `Backend.Shell`**） | `packages/desktop/src/types/generated/bindings.ts`、`bindings.zod.ts`；`packages/desktop/src-tauri/src/bindings/mod_test.rs`；`packages/desktop/src/app.test.tsx`、`src/lib/ipc-contract.test.ts`；`packages/desktop/src/views/architecture/**/*.test.{ts,tsx}`（含 `lib/surface-items.test.ts`、`hooks/use-archi-module.test.ts`）、`packages/desktop/src/views/changes/change-detail-view.test.tsx` | `cargo run -p export-bindings`（既有） | tauri-specta 生成 |
| C10 版本纪律 | `version` patch +1 | `packages/desktop/package.json` | — | JSON |

## 关键设计决策（DD）

| # | 决策 | 落点 |
|---|---|---|
| DD1 | `Collected` 增 `modules: BTreeMap<String, ModuleEntry>` 与 `use_facts: Vec<UseFact>`；`ModuleEntry { direct: Vec<usize>, reachable: bool, in_test: bool, file: String }`（`direct` = 该模块内 `owner == None` 的符号下标，声明序）；`UseFact { module: String, reachable: bool, in_test: bool, public: bool, segments: Vec<String>, local: String, renamed: bool }`；根模块键 `""` 由 `extract_crate` 登记（`reachable = true`、`in_test = false`、`file = entry`）。child 模块路径一律 `父路径 + mod ident`（内联 / `mod op;` / `#[path]` 三形态同一拼法；`#[path]` 不拆路径段） | `api/extract/rust.rs` |
| DD2 | 内联 mod 双递归清理：`walk_items` 增 `descend_inline: bool`，仅在 `item_mod.content` 分支且 `descend_inline == true` 时递归 `walk_items`（`extract_file` → true；`extract_crate` 与 `walk_modules` → false，内联体由 `walk_modules` 收走）。钉点：既有测试 `inner.len() == 2` → 1 同批改 | `api/extract/rust.rs`、`api/extract/rust_test.rs` |
| DD3 | 路径归一 + 最长前缀：`segments` 前导 `crate::` 截断；`self::` → 当前 module；`super::` 逐级弹出（越界 ⇒ 失败）；前导 `::` 与裸路径统一「先试 `fact.module`、再试 crate 根」；对每个 base 取最长命中 `modules` 键（含空串根），剩 1 段为名。exports 表键 = `(module, 名字)`，初值 = 各模块 `direct` 符号（`owner == None`），物化后把 `(fact.module, local)` 登记进 exports（别名链可解）。`resolve_aliases(&mut Collected)` 只对 `renamed == true` 物化：克隆目标符号（全 kind、`params` / `returns` / `is_async` 随克隆），`name = local`、`owner = None`、`file` / `line` 取目标定义处；多趟不动点 + visited 防环；不可解析静默跳过（零 finding、零 panic）。`Name` 叶维持既有 `collect_reexports` → `upgrade_reexported` 按名升格（零路径解析） | `api/extract/rust.rs` |
| DD4 | 物化可见性三判定：`fact.in_test`（use 项所在 `#[cfg(test)]` 子树，含继承）→ `TestOnly`；否则 `fact.public && module.reachable` → `External`（`module.reachable` = 该模块经 `pub mod` 链可达，含通配前缀命中）；否则 `CrateOnly`。`pub(crate) use` 不登记（只收 `is_pub`）；`use` 项的 `vis` 为 `pub(in …)` 一类也按 `is_pub` 同一判定（`is_pub` 只看 `Visibility::Public`） | `api/extract/rust.rs` |
| DD5 | 边界命中：`walk_modules` 命中 `is_boundary(&module_file, boundaries)` 时**不再直接 skip**——读 + `syn::parse_file` 边界文件（新增第 4 处 `syn::parse_file` 调用，既有锚 3 → 4 同批），把该模块内直接声明的自由符号（`owner == None`；`struct` / `trait` / `enum` / `fn`）登记进 `Collected.boundary_symbols: BTreeMap<String, Vec<ApiSymbol>>`（键 = 该模块的逻辑路径），**不进** `symbols`、不进 `modules`、不进父导出集；子树不进入（`mod` 子模块仍跳过）。`resolve_aliases` 查 `modules` 未命中时回退 `boundary_symbols`（同一最长前缀），命中即克隆目标符号 | `api/extract/rust.rs` |
| DD6 | op 指针 predicate 与解析单点同处 `api/contract.rs`（与 `is_reexport_entry` 同址）：`pub(crate) fn op_reexport_fragment(reference: &str) -> Option<&str>`（字符串层：文件部分以 `SCHEMA_FILE_SUFFIX` 收尾、fragment 恰 `#/properties/<op>`、`<op>` 非空、无 `/`、过 `is_identifier`）；`pub(crate) fn is_op_reexport(property: &Value) -> bool`（对象恰一键 `$ref` 且其串过 `op_reexport_fragment`）。共用方：`schema::verify_shape`、`contract::from_schema`、`check::cross_file_refs` / `ref_problem`、`naming::verify_companions`、`dto::interface_asset`、`api::reexport_aliases_of` | `api/contract.rs` |
| DD7 | `verify_shape` 的 `properties.<k>.$ref` 分支判序：① `reference.strip_prefix("#/$defs/")` → 既有本地同名镜像判（逐字不变）；② `op_reexport_fragment(reference)` 有值 → 再判 `is_constructor(key)` ⇒ 专用 `ApiError`（点名别名与出路：模块级 op 别名 MUST NOT 用构造器名，构造入口写 `$defs.<T>.x-constructor` / `x-static`），普通名 ⇒ 放行；③ 其余 ⇒ 三形态出路 `ApiError`（`x-function` / 本文件 `#/$defs/<名>` / 同 crate 子元素 `<rel>.schema.json#/properties/<op>`）。本地 `#/properties/<op>` 落 ③（文件部分为空，不是 op 指针）。`$defs` 条目与值位的 op 指针继续被既有 `is_external_ref` / `walk_refs` 拒（零改动）；`verify_ref_prefix` 遍历全部 `$ref` 自动覆盖 op 指针文件部分；`verify_mirror` / `verify_defs` 零改动 | `api/schema.rs` |
| DD8 | `Contract` 投影：`from_schema` 的 `properties.<k>.$ref` 分流——`#/$defs/` 原路；op 指针 → `reexport_target(fqn, reference)` 反查目标 FQN（`None` ⇒ 跳过，与透传分支同口径；非法文件部分已被 `verify_ref_prefix` 拒）→ `op_reexports[k] = OpReexport { target_fqn, op }`、`public_surface[k] = ExportKind::Function`、`ops.push(ContractOp { id: k, line: 0, signature: json!({}), reexport: Some(op) })`；`x-function` 分支补 `reexport: None`。`module_refs` 目标来源 = `contract.reexports.values()` ∪ `contract.op_reexports.values().map(\|r\| r.target_fqn)`（既有 dedupe / 形态筛同一条通路） | `api/contract.rs`、`api/mod.rs` |
| DD9 | 两渲染器 op 段按 `op.reexport` 分流：① `target_fqn == contract.fqn`（同 element，无子元素）⇒ 退化既有常规形态（Rust `pub type <F> = <op_function_type>;`；TS 既有 `export type <F> = <function_type>;`）；② 否则查 `modules.get(target_fqn)`：Rust 命中且 `module_path` 非空 ⇒ `pub type <F> = <module_path>::<目标 op PascalCase>;`；TS 命中且有 `ts_specifier` ⇒ `export type { <目标 op PascalCase> as <F> } from '<转义后 specifier>';`；③ 查表缺席 ⇒ `// 透传自 <目标 FQN>`（`rust_comment_text` / `ts_comment_text` 转义，一行、不 panic、不产半截语句）。witness `op_witness` 不变（`super::<别名>`）；`op.signature.owner` 为 `None`。`declared_ops` 零改动（构造器名已被写闸挡在 op reexport 之外） | `api/emit/rust.rs`、`api/emit/ts.rs` |
| DD10 | `reexport_aliases_of(root, elements, target_fqn)`（`api/mod.rs`，`pub(crate)`）：按 `.` 逐级截 `target_fqn` 的前缀 FQN（不含自身、不含空）；每级须在 `elements` 中存在且 `paths::schema_path(root, ancestor)` 在盘（读失败 / 非 JSON 跳过）；读 JSON：`properties.<alias>` 是 op 指针且 `reexport_target(ancestor, ref) == target_fqn` ⇒ `{ name: <op>, element: ancestor, alias }`；`$defs.<alias>` 纯透传条目（`is_reexport_entry`）且 `reexport_target == target_fqn` ⇒ `{ name: ref_name(ref), element: ancestor, alias }`（`$defs` 类型透传同表命中）。结果按 `(name, element, alias)` 字典序（确定性）；一跳、零全仓扫描、零 `load_contracts` | `api/mod.rs` |
| DD11 | `dto::interface_asset` 加别名入参：`fn interface_asset(root: &Path, fqn: &str, aliases: Vec<ArchiReexportAlias>) -> ArchiInterfaceAsset`；`ops` 收集 = `property.get(X_FUNCTION).is_some() \|\| is_op_reexport(property)`；`present = false` / 读取失败 / JSON 坏 ⇒ `reexported_as: Vec::new()`；`module_detail` 用 `model.elements.iter().map(to_element).collect::<Vec<_>>()` 调 `api::reexport_aliases_of(root, &elements, fqn)` 传入；其余逐字不变 | `dto.rs` |
| DD12 | 知识两句（追加在 `archi-knowledge.md` 第 14 行「跨元素复用类型写 `$ref`…」段末，同段续写、不新增段）：**op reexport 形态**「op reexport 形态：`properties.<别名>` 用 `$ref` 指向同 crate 子元素 schema 的 op（`<相对前缀><叶段>.schema.json#/properties/<op>`；子留 `validate`、父出 `ask_validate`）；`.i.rs` 出 `pub type AskValidate = crate::ask::Validate;`（手写父 `pub use ask::validate as ask_validate;`）。」+ **生成形态**「跨元素复用类型的生成形态：`.i.rs` 出 `pub use <模块路径>::<名>;`（父 `pub`、目标 `module` 为 `pub(crate) use`），`.i.ts` 出 `export type { Validate as AskValidate } from '<specifier>';`；查表缺席只出 `// 透传自` 注释。」（两句合计 575 B ⇒ 预期骨架 9004 / 全文 9193；门限 9020 / 9209 与派生段 189 B 不动；超限按下文「压缩同段冗余」兜底）。零 `<>` 空占位、零 `<FQN>` 字面、零 `{{` | `archi-knowledge.md`、`archi_knowledge_test.rs` |
| DD13 | `check.rs`：`cross_file_refs` 返回三元组（`(name, reference, op_pointer: bool)`，`op_pointer = op_reexport_fragment(reference).is_some()`）；`properties.<k>.$ref` 含 `.schema.json#` 者逐键收（`name` = 属性键）；`ref_problem` 末段对 op 指针要求 `contract.public_surface.get(referenced) == Some(&ExportKind::Function)`，否则文案点名「类别非 Function」；`undeclared` 名字清单 `sort_unstable()` 后 `dedup()`；`remedies` 的 Rust `missing_functions` 既有分句逐字保留，追加 `"父模块可用 \`pub use <mod>::<原> as <别名>;\` 把子模块函数以别名纳入导出集"` 一项（`Vec<&'static str>` join 以「；」连接） | `api/check.rs` |
| DD14 | 前端 `function-ref` 支的签名渲染复用既有单点：`api-item-drawer.tsx` 新子组件持有 `useFileText(root, targetPath)`，读到目标 schema 后调 `interfaceItemDetail(targetSchema, 'function', op)`（`properties[op]` 带 `x-function` ⇒ 返回 `{ kind:'function', function }`）复用 `FunctionBlock`；`interface-detail.ts` 新增 `resolveRefTarget(schemaPath, reference)` 做 `filePart \| '#/properties/<op>'` 拆分与 `dirname(schemaPath) + filePart` 的 `.` / `..` 归一（纯函数，零 IO）。不新增 `export functionView`（避免测试专用导出 / 二套投影） | `lib/interface-detail.ts`、`components/dashboard/api-item-drawer.tsx` |
| DD15 | 徽章与别名查找：`api-panel.tsx` 用 `asset.reexportedAs.find((a) => a.name === item.name)`；`callers.length === 0` 且命中 ⇒ 渲 `Badge`（文案 `再导出 → <element>.<alias>`，`data-testid="archi-api-reexport-badge"`），不裸显「引用 0」；`callers` 非空时徽章只作补充（不替代引用数）。`ApiPanel` 把 `reexportedAs` 传给 `ApiItemDrawer`；抽屉被引用页签：`callers.length === 0` 且命中别名 ⇒ `无直接引用；经 <element>.<alias> 再导出`，导出方渲染 `<Button onClick={() => onFocus(alias.element)}>`（复用既有 `onFocus`，零新 invoke） | `api-panel.tsx`、`api-item-drawer.tsx` |

## 变更清单

> 本表是**源码文件范围的唯一权威**。路径均为 repo 相对；`### 模块 <FQN>` 的字段取 `archi_detail` 读数（`入口` / `覆盖`）与单值四态 `修改意图`。不涉及的子表整段省略并以 HTML 注释标注原因。不含任何「测试单元」列。

### 模块 `Backend.Core.Archi`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/`（单条）
- **修改意图**：`新增行为`（新契约词汇 / 新取数形态 / 新读面字段；判据语义零改动）

**新增文件**

<!-- 零新增：全部改动落在既有文件内；拓扑零改动、无新模块。 -->

**修改文件**

| 路径 | 修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust.rs` | ① `Collected` 增 `modules` / `use_facts` / `boundary_symbols`（`ModuleEntry` / `UseFact` 新类型）；② `walk_items` 增 `descend_inline: bool`（清内联 mod 双递归）；③ `walk_modules` 增 `module_path: &str`（child = 父路径 + `mod` ident），逐模块登记 `modules` 与 `collect_use_facts`；边界命中改为读 + parse 登记 `boundary_symbols`（不再只 skip）；④ `flatten_use_tree` 的 `Rename` 叶产 `UseFact`（保留原路径段 + `local` = 别名）；⑤ 新增 `resolve_aliases(&mut Collected)`（DD3 / DD4 的路径归一、最长前缀、exports 命中、不动点 + visited、三判定 visibility、失败静默） | C1；DD1–DD5 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs` | `verify_shape` 的 `properties.<k>.$ref` 分支加 op 指针判定（`op_reexport_fragment`）与构造器名拒收（专用文案点名别名与出路）；`shape_error` 与 `$ref` 错误文案扩三形态出路；`verify_mirror` / `verify_defs` / `walk_refs` / `verify_ref_prefix` 零改动 | C2；DD7 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/contract.rs` | 新增 `OpReexport { target_fqn: String, op: String }`；`Contract` 增 `op_reexports: BTreeMap<String, OpReexport>`；`ContractOp` 增 `reexport: Option<OpReexport>`；新增 `op_reexport_fragment` / `is_op_reexport`（与 `is_reexport_entry` 同址单点）；`from_schema` 的 `properties.$ref` 分流（DD8） | C3；DD6、DD8 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/naming.rs` | `verify_companions` 的 `declared` 收集：`properties` 里非 `x-function` 且非 op reexport 的键才入（`&& !is_op_reexport(property)`）；其余逐字不变 | C3；DD6 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/check.rs` | `cross_file_refs` 扩 `properties` 层外部 `$ref`（带 op 指针标记）；`ref_problem` 末段加类别判（op 指针要求目标 `public_surface[referenced] == ExportKind::Function`）；`undeclared` 名字清单去重（`Report / Report` → `Report`）；`remedies` Rust `missing_functions` 出路句追加 `pub use <mod>::<原> as <别名>;` 句；判定语义、首错序、`category_of` / `severity()` 消费面逐字不变 | C4；DD13 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs` | `module_refs` 目标来源加 `contract.op_reexports.values().map(\|r\| r.target_fqn)`；新增 `pub(crate) fn reexport_aliases_of(root: &Path, elements: &[ArchiElement], target_fqn: &str) -> Vec<ArchiReexportAlias>`（DD10）；`ApiSnapshot` / 出口零改动 | C5 / C6；DD8、DD10 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs` | `render_scope` 的「函数类型别名」段按 `op.reexport` 分流：同 element 退化常规 `pub type`；`module_path` 命中 ⇒ `pub type <F> = <module_path>::<目标 op PascalCase>;`；缺席 ⇒ `// 透传自` 注释；witness / 其余逐字不变 | C5；DD9 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts.rs` | 同上段 TS 侧：`export type { <目标 op PascalCase> as <F> } from '<specifier>';`（specifier 缺失 ⇒ 注释降级）；同 element 常规 `function_type` 形态；其余逐字不变 | C5；DD9 |
| `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust_test.rs` | **同批随动（既有断言）**：`extract_crate的modrs形态与内联mod` 的 `inner.len() == 2` → `1`（附注更新）；`rust侧visibility值域三值且零unused` 的三值合计 `17` → 实测（预期 20 = External / CrateOnly / TestOnly 各 +1）；`rust侧走ast不截行且零正则` 的 `syn::parse_file` 恰 `3` → `4`（边界文件解析，文案同步）；`file形参保持私有` 的 `file: file.to_owned()` 2 处 / `fn walk_items(` 1 处 / `fn function_symbol(` 1 处不变（预期保持，如实测变化按新值重冻并说明） | 4 条源码锚 + 1 钉点；新用例（别名五种形态 / 边界表 / 不可解）归测试相位 |
| `packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs` | `ArchiApiFindingKind::ApiRefMissing` 的文档句补「射程含 `properties` 层外部 op 指针且目标类别须 Function」（词面、档位、桶、`ALL: [Self; 11]` 逐字不变） | AC-5；与 schema `$defs.ArchiApiFindingKind` 描述句同文 |
| `packages/desktop/src-tauri/crates/core/archi/src/dto.rs` | 新增 `ArchiReexportAlias { name: String, element: String, alias: String }`（`Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type` + `#[serde(rename_all = "camelCase")]`）；`ArchiInterfaceAsset` 增 `reexported_as: Vec<ArchiReexportAlias>`（声明序在 `abstract_note` 之后，线名 `reexportedAs`）；`interface_asset` 加 `aliases: Vec<ArchiReexportAlias>` 入参与 `ops` 收集扩到 `∨ is_op_reexport`；`module_detail` 调 `api::reexport_aliases_of`；doc 注释与 schema 描述同文（`ops` / 类型描述 / `reexportedAs`） | C6；DD11；AC-8 |
| `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` | **本相位已由 `archi_contract(action = "generate")` 再生**（生成物，MUST NOT 手改）：`ArchiInterfaceAsset.reexported_as: Vec<ArchiReexportAlias>` + `pub struct ArchiReexportAlias` + `Contract.op_reexports` / `ContractOp.reexport` / `pub struct OpReexport` + 描述注释（含 `ArchiApiFindingKind` 的 `apiRefMissing` 变体文档句） | 契约资产同步；手写侧由 `dto.rs` / `contract.rs` 同批对齐 |

**公共函数 / API**

> **口径**：`Archi.schema.json` 的 `properties` 键面只有 9 个只读 op（`is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` / `load_config`）+ 36 个类型导出；下列 `pub` 函数大多**不在**该键面（接口面留白 / 无可用契约——历史未声明，本变更不补 `properties` 键，理由：补键会搅动 `properties` 计数与既有判据读数，超出 AC）。`Contract` / `ContractOp` / `OpReexport` 的**形状**已写进 `$defs` 内部定义（DD 见「类型定义」）。

| 标识符 | 所在文件 | 新增 / 修改 | 完整签名 | 说明 | 契约处置 |
|---|---|---|---|---|---|
| `extract_file` | `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust.rs` | 修改（行为；签名不变） | `pub fn extract_file(file: &str, source: &str, crate_name: &str) -> Vec<ApiSymbol>` | 单文件抽取：`walk_items(descend_inline = true)` 清内联 mod 双递归；`collect_use_facts` + `resolve_aliases` 物化 Rename 叶别名（DD3 / DD4）；边界表为空（无模块树） | 不适用（模块内） |
| `extract_crate` | 同上 | 修改（行为；签名不变） | `pub fn extract_crate(root: &Path, entry: &str, boundaries: &[String]) -> Vec<ApiSymbol>` | 整包抽取：`walk_items(descend_inline = false)` + `walk_modules(module_path)` 建模块表与 `use_facts`；边界命中登记 `boundary_symbols`；完成一趟 `resolve_aliases`；`upgrade_reexported` 既有按名升格不动 | 不适用（模块内） |
| `validate_schema` | `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs`（`src/lib.rs` 出口） | 修改（行为；签名不变） | `pub fn validate_schema(fqn: &str, text: &str) -> Result<Contract, ApiError>` | 写闸 `verify_shape` 放行 `properties.<k>` 外部 op 指针（`op_reexport_fragment` + `is_identifier` 约束）并拒收构造器名别名；错误文案扩三形态出路（DD7）；`verify_mirror` / `verify_defs` / `walk_refs` 零改动；`verify_ref_prefix` 自动覆盖 properties 层外部 `$ref` | 接口面留白 / 无可用契约（不在 schema `properties` 键面；理由见本表口径） |
| `Contract::from_schema` | `packages/desktop/src-tauri/crates/core/archi/src/api/contract.rs` | 修改（行为；签名不变） | `pub fn from_schema(fqn: &str, file: &str, schema: &Value) -> Contract` | `properties.$ref` 分流（`#/$defs/` 原路 / op 指针 → `op_reexports` + `public_surface: Function` + `ContractOp { signature: {}, reexport: Some }`）；`x-function` 支补 `reexport: None`（DD8） | 进契约（`Contract.op_reexports` / `ContractOp.reexport` / `OpReexport` 已落 `$defs` 内部定义） |
| `render`（Rust） | `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs` | 修改（行为；签名不变） | `pub fn render(contract: &Contract, schema: &Value, meta: &ApiMeta, target: &EmitTarget, schemas: &BTreeMap<String, Value>) -> String` | op 段对 reexport op 出 `pub type <F> = <module_path>::<目标 op PascalCase>;`（同 element 退化常规 `op_function_type`；查表缺席只出 `// 透传自` 注释）；witness 不变（DD9） | 不适用（模块内） |
| `render`（TS） | `packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts.rs` | 修改（行为；签名不变） | `pub fn render(contract: &Contract, schema: &Value, meta: &ApiMeta, target: &EmitTarget, _schemas: &BTreeMap<String, Value>) -> String` | op 段对 reexport op 出 `export type { <目标 op PascalCase> as <F> } from '<specifier>';`（specifier 缺失 ⇒ 注释降级；同 element 常规 `function_type`）（DD9） | 不适用（模块内） |
| `module_detail` | `packages/desktop/src-tauri/crates/core/archi/src/dto.rs` | 修改（返回字段增；签名不变） | `pub fn module_detail(root: &Path, fqn: &str) -> Result<ArchiModuleDetail, String>` | 经 `api::reexport_aliases_of(root, &elements, fqn)` 取父链一跳别名传入 `interface_asset`；`assets.interface` 多 `reexportedAs` 且 `ops` 含 op reexport 键；其余逐字不变 | 进契约（`ArchiInterfaceAsset.reexportedAs` 已落 `$defs`） |

**内部接线面**（非公共 API；登记落位与签名，防实现分叉）

| 标识符 | 所在文件 | 新增 / 修改 | 签名 | 说明 |
|---|---|---|---|---|
| `ModuleEntry` · `UseFact`（及 `Collected` 的三个新字段） | `.../api/extract/rust.rs` | 新增（文件内私有） | `struct ModuleEntry { direct: Vec<usize>, reachable: bool, in_test: bool, file: String }` / `struct UseFact { module: String, reachable: bool, in_test: bool, public: bool, segments: Vec<String>, local: String, renamed: bool }` | DD1；`boundary_symbols: BTreeMap<String, Vec<ApiSymbol>>` 同处 |
| `collect_use_facts` / `resolve_aliases` | 同上 | 新增（文件内私有） | `fn collect_use_facts(items: &[syn::Item], module: &str, reachable: bool, in_test: bool, collected: &mut Collected)` / `fn resolve_aliases(collected: &mut Collected)` | DD3 / DD5 的实现单点；`walk_modules` 三形态（内联 / 文件 / `#[path]`）共用同一拼法 |
| `op_reexport_fragment` / `is_op_reexport` | `.../api/contract.rs` | 新增（`pub(crate)`） | `pub(crate) fn op_reexport_fragment(reference: &str) -> Option<&str>` / `pub(crate) fn is_op_reexport(property: &Value) -> bool` | DD6 单点（写闸 / 装载 / naming / check / emit / dto / `reexport_aliases_of` 共用） |
| `OpReexport` | 同上 | 新增（`pub`；`$defs.OpReexport` 内部定义镜像） | `pub struct OpReexport { pub target_fqn: String, pub op: String }` | `Contract.op_reexports` 的值；`ContractOp.reexport` 的载荷 |
| `reexport_aliases_of` | `.../api/mod.rs` | 新增（`pub(crate)`） | `pub(crate) fn reexport_aliases_of(root: &Path, elements: &[ArchiElement], target_fqn: &str) -> Vec<ArchiReexportAlias>` | DD10；一跳父链扫描，读 JSON 仅祖先链 |
| `interface_asset`（签名变化） | `.../dto.rs` | 修改（文件内私有） | `fn interface_asset(root: &Path, fqn: &str, aliases: Vec<ArchiReexportAlias>) -> ArchiInterfaceAsset` | DD11；`present = false` / 读失败 / 坏 JSON ⇒ 空数组 |
| `cross_file_refs`（返回形态） | `.../api/check.rs` | 修改（文件内私有） | `fn cross_file_refs(schema: &Value) -> Vec<(String, String, bool)>` | DD13：第三位 = 是否 op 指针（`op_reexport_fragment` 单点判） |

**类型定义**

| 类型名 | 所在文件 | 新增 / 修改 | 说明 | 契约处置 |
|---|---|---|---|---|
| `ArchiReexportAlias` | `.../dto.rs`（`$defs.ArchiReexportAlias` → `lib.i.rs` 声明副本） | 新增 | `{ name: String, element: String, alias: String }`；`specta::Type` + `rename_all = "camelCase"`；出线 DTO（AC-8） | **进契约**（本相位已落 `$defs`） |
| `ArchiInterfaceAsset` | `.../dto.rs`（`$defs.ArchiInterfaceAsset`） | 修改 | 增 `reexported_as: Vec<ArchiReexportAlias>`（声明序在 `abstract` 之后，线名 `reexportedAs`）；`ops` 语义扩到 `x-function ∨ op reexport`；既有九字段零改动 | **进契约**（本相位已落）+ 随 `bindings:export` 出线（模块组 5） |
| `OpReexport` | `.../api/contract.rs`（`$defs.OpReexport` → `lib.i.rs` 声明副本） | 新增 | `{ target_fqn: String, op: String }`；`Debug, Clone, PartialEq, Eq`（+ 由 `$defs` 生成副本带 serde / specta 派生，`snake_case`） | 进契约（`$defs` 内部定义，非 `properties` 导出；本相位已落） |
| `Contract` | `.../api/contract.rs`（`$defs.Contract`） | 修改 | 增 `op_reexports: BTreeMap<String, OpReexport>`（尾部追加） | 进契约（`$defs` 内部定义；本相位已落） |
| `ContractOp` | 同上（`$defs.ContractOp`） | 修改 | 增 `reexport: Option<OpReexport>`（尾部追加）；`signature` 对 reexport op 恒 `json!({})` | 进契约（`$defs` 内部定义；本相位已落） |
| `Collected` / `ModuleEntry` / `UseFact` | `.../api/extract/rust.rs` | 修改 / 新增（私有） | 见内部接线面 | 不适用（模块内） |
| `ArchiApiFindingKind` | `.../drift/report.rs`（`$defs.ArchiApiFindingKind`） | —（词面零改动；仅 `ApiRefMissing` 文档句） | 仍十一值、`ALL: [Self; 11]`、`as_str` / `severity` / `category_of` 逐字不变 | 不改契约（描述句本相位已同步） |

**契约资产**

| 资产 | 路径 | 新增 / 修改 | 说明 |
|---|---|---|---|
| 接口定义 | `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | 修改（**本相位已落**） | `$defs.ArchiReexportAlias` 新增（`name` / `element` / `alias` + required）；`$defs.ArchiInterfaceAsset.reexportedAs` 新增（`type: array`、`items: $ref ArchiReexportAlias`）+ `required` 追加（声明序在 `abstract` 之后）+ `ops` 与类型描述更新；`$defs.OpReexport` 新增 + `$defs.Contract.op_reexports`（`required` 追加）+ `$defs.ContractOp.reexport`（`anyOf` `OpReexport` / `null` + 描述更新）；`$defs.ArchiApiFindingKind` 的 `apiRefMissing` 描述补射程句。`properties` 45 键 / `$defs` 既有条目零移除 |
| 生成物 | `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` | 修改（**本相位已生成**） | `archi_contract(action = "generate")` 的产物；MUST NOT 手改 |
| 模块文档 | `.dev-team/architecture/models/Backend/Core/Archi.md` | 零改动 | 既有表述无与本次规则变更冲突处（文中「再导出」只讲 crate 根遮罩，不涉 op reexport / 取数器）；proposal `doc` 列明写不在本相位更新 |
| 模型声明 | `.dev-team/architecture/graph/model/02-backend-core.toml` | 零改动 | 拓扑零改动（无新元素 / 新边 / kind 改动） |

### 模块 `Backend.Infra.AgentRuntime`

- **入口**：`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/agent/`（单条）
- **修改意图**：`修改行为`（`archi_detail` 读面新增/扩面字段随内核投影自动到场；知识骨架两句 + 体量锚重冻）

**新增文件**

<!-- 零新增：全部改动落在既有文件内。 -->

**修改文件**

| 路径 | 修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md` | 「三资产分工」段（第 14 行 `跨元素复用类型写 $ref` 段末同段续写）追加 DD12 的两句：op reexport 形态句 + 跨元素复用类型生成形态句；不删七段任何段、不改既有句 | 骨架 / 全文实测重冻（预期 9004 / 9193 B）；门限 9020 / 9209 与派生段 189 B 不动；超限时压缩同段冗余表述（不动既有断言 needle） |
| `packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs` | **同批随动（既有断言）**：`骨架与全文双门限冻结` 的精确值 `8429` / `8618` → 实测值（预期 `9004` / `9193`），同文件其余 `8429` / `8618` 字面（`体量冻结重冻实测值与门限一致` / `体量冻结派生段追加且行尾归一` / `体量门限文案随动` / `体量冻结超限文案如实且结构未动` 的断言与文案）按同值替换；两处门限文案与 `增量全在骨架` 的 189 B 不动；新句式断言（两句关键串）归测试相位 | 旧精确值必红，必须同批重冻（AC-7） |

<!-- 公共函数 / API：本模块零公开函数签名改动 —— archi_detail 执行体（sdk/archi_tool.rs）与工具描述面（sdk/mount.rs）零改动，新字段随 Backend.Core.Archi 的 dto::module_detail 投影自动带出；AgentRuntime.schema.json 零 diff，本变更读面增量在其接口面为 接口面留白 / 无可用契约。 -->

<!-- 类型定义：本模块零类型新增 / 修改（无 DTO；知识文本非类型）。 -->

**契约资产**

| 资产 | 路径 | 新增 / 修改 | 说明 |
|---|---|---|---|
| 接口定义 | `.dev-team/architecture/models/Backend/Infra/AgentRuntime.schema.json` | 零改动 | `archi_detail` 是 agent 工具、不在该 schema 的 op 键面；`tool_surface` 不逐参数描述 |
| 模块文档 | `.dev-team/architecture/models/Backend/Infra/AgentRuntime.md` | 零改动 | proposal `doc` 列明写零改动 |
| 模型声明 | `.dev-team/architecture/graph/model/03-backend-infra.toml` | 零改动 | 拓扑零改动 |

### 模块 `Desktop.Views.Architecture`

- **入口**：**未声明**（模型 `entry` 省略，`resolvedEntry = { path: null, absence: "undeclared" }`；本相位不补、不按语言约定推定）
- **覆盖**：`./packages/desktop/src/views/architecture/`（单条）
- **修改意图**：`新增行为`（公共面行内再导出徽章 + 抽屉 `function-ref` 第三态 + 被引用别名可点）

**新增文件**

<!-- 零新增：全部改动落在既有文件内。 -->

**修改文件**

| 路径 | 修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src/views/architecture/lib/interface-detail.ts` | `InterfaceItemDetail` 联合新增 `{ kind: 'function-ref'; name: string; target: string }`；`interfaceItemDetail` 的 `kind === 'function'` 支改三态（`'x-function' in property` → 既有 `function`；`typeof property.$ref === 'string'` → `function-ref`；其余 → `null`）；新增 `export function resolveRefTarget(schemaPath: string, reference: string): { path: string; op: string } \| null`（拆 `filePart \| '#/properties/<op>'`，`dirname(schemaPath) + filePart` 按 `.` / `..` 归一；非 `.schema.json#` / 无 `/properties/` ⇒ `null`）；`functionView` 与其它投影零改动 | DD14；AC-6 |
| `packages/desktop/src/views/architecture/components/dashboard/api-item-drawer.tsx` | ① `ApiItemDrawerProps` 增 `reexportedAs: ArchiReexportAlias[]`（`import type { ArchiReexportAlias, SurfaceItemKind } from …`，`ApiPanel` 传 `asset.reexportedAs`）；② 「属性 / 签名」页签新增 `function-ref` 子组件：`resolveRefTarget(schemaPath, detail.target)` → `useFileText(root, target.path)` → 解析 JSON 后 `interfaceItemDetail(targetSchema, 'function', detail.op)` 取 `FunctionView` → 复用 `FunctionBlock` 渲真签名 + 一行 `透传自 <target>`；读不到 / 解析不出 / 条目缺失 ⇒ 降级 `透传引用 <target>`（`data-testid="archi-api-drawer-function-ref"`）；③ 「被引用」页签：`callers.length === 0` 且有 `reexportedAs.find(a => a.name === item.name)` 别名时显示 `无直接引用；经 <element>.<alias> 再导出`（导出方 `Button`，`onClick={() => onFocus(alias.element)}`）；④ 其余逐字不变 | DD14 / DD15；零新 invoke（只多一次既有 `read_file` 按需读） |
| `packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx` | 行「被引用」列：`callers.length === 0` 且 `asset.reexportedAs.find(a => a.name === item.name)` 命中时改呈 `Badge variant="secondary"`（文案 `再导出 → <element>.<alias>`，`data-testid="archi-api-reexport-badge"`），不裸显「引用 0」；`callers` 非空时徽章只作补充；`<ApiItemDrawer … reexportedAs={asset.reexportedAs} />`；分组 / 排序 / 四态 / 其余 testid 逐字不变 | DD15；function 组自动含 op reexport 条目（读 `asset.ops`，零改动） |
| `packages/desktop/src/views/architecture/components/dashboard/api-panel.test.tsx` | **同批随动（编译）**：`asset()` 夹具补 `reexportedAs: []`（新必填字段 ⇒ TS 必红） | 新用例（徽章 / 抽屉 function-ref / 被引用别名）归测试相位 |
| `packages/desktop/src/views/architecture/components/architecture-panel.test.tsx` | **同批随动（编译）**：`interfaceOf` 夹具补 `reexportedAs: []` | 同上 |
| `packages/desktop/src/views/architecture/architecture-view.test.tsx` | **同批随动（编译）**：`interfaceAsset` 夹具补 `reexportedAs: []` | 同上 |
| `packages/desktop/src/views/architecture/lib/surface-items.test.ts` | **同批随动（编译）**：`asset()` 夹具补 `reexportedAs: []`（`asset(overrides: Partial<ArchiInterfaceAsset>): ArchiInterfaceAsset` 返回标注 ⇒ 新必填字段缺省 TS2741） | 同上；夹具供 `surfaceGroups` / `surfaceUsage` 调用，两生产函数零改动 |
| `packages/desktop/src/views/architecture/hooks/use-archi-module.test.ts` | **同批随动（编译）**：`detailOf()` 的 `interface` 字面量补 `reexportedAs: []`（`detailOf(fqn: string): ArchiModuleDetail` 返回标注 ⇒ 缺必填字段 TS2741；`:148` 的 `...base.assets.interface` 展开随之带出，无需另改） | 同上 |

**公共函数 / API**

> 本模块 `api = declared` 且 `Views/Architecture.schema.json` 留白在案（空 `$defs` / 空 `properties`）——下列文件级导出**接口面留白 / 无可用契约**（原因：前端视图元素历史留白、无跨元素契约面；本变更维持留白，不写 schema）。

| 标识符 | 所在文件 | 新增 / 修改 | 完整签名 | 说明 | 契约处置 |
|---|---|---|---|---|---|
| `interfaceItemDetail` | `packages/desktop/src/views/architecture/lib/interface-detail.ts` | 修改（返回联合多一支） | `export function interfaceItemDetail(schema: unknown, kind: SurfaceItemKind, name: string): InterfaceItemDetail \| null` | `kind === 'function'` 三态（`x-function` / `$ref` → `function-ref` / `null`）；`class` / `type` / `reexport` 三支逐字不变 | 接口面留白 / 无可用契约 |
| `resolveRefTarget` | 同上 | 新增 | `export function resolveRefTarget(schemaPath: string, reference: string): { path: string; op: string } \| null` | 拆 `filePart \| '#/properties/<op>'` + `dirname(schemaPath) + filePart` 归一（纯函数、零 IO）；非外部 op 指针形态 ⇒ `null` | 接口面留白 / 无可用契约 |
| `ApiItemDrawer` | `.../components/dashboard/api-item-drawer.tsx` | 修改（props 增 `reexportedAs`） | `export function ApiItemDrawer({ root, item, schemaPath, generatedPath, reexportedAs, fqn, onClose, onFocus }: ApiItemDrawerProps): React.JSX.Element` | 属性页签 `function-ref` 支 + 被引用页签别名可点；其余逐字不变 | 接口面留白 / 无可用契约 |
| `ApiPanel` | `.../components/dashboard/api-panel.tsx` | 修改（行为；签名不变） | `export function ApiPanel({ asset, loading, error, relations, fqn, onFocus, root, schemaPath, generatedPath }: ApiPanelProps): React.JSX.Element` | 行内再导出徽章（DD15）；`ApiPanelProps` 零改动（`asset` 自带新字段） | 接口面留白 / 无可用契约 |

**类型定义**

| 类型名 | 所在文件 | 新增 / 修改 | 说明 | 契约处置 |
|---|---|---|---|---|
| `InterfaceItemDetail` | `packages/desktop/src/views/architecture/lib/interface-detail.ts` | 修改 | 联合新增 `{ kind: 'function-ref'; name: string; target: string }`（`target` = `properties.<k>.$ref` 原文）；既有 `class` / `function` / `type` / `reexport` 四支逐字不变 | 接口面留白 / 无可用契约 |
| `ApiItemDrawerProps` | `.../components/dashboard/api-item-drawer.tsx` | 修改 | 增 `reexportedAs: ArchiReexportAlias[]`（`import type` 自 `@/types/generated/bindings`） | 接口面留白 / 无可用契约 |

**契约资产**

| 资产 | 路径 | 新增 / 修改 | 说明 |
|---|---|---|---|
| 接口定义 | `.dev-team/architecture/models/Desktop/Views/Architecture.schema.json` | 零改动（留白维持） | `$defs {}` + `properties {}` 逐字不变；接口面留白 / 无可用契约（见上表口径） |
| 生成物 | — | 无（`generatedPath = null`） | 接口面留白 ⇒ 零生成物 |
| 模块文档 | `.dev-team/architecture/models/Desktop/Views/Architecture.md` | 零改动 | proposal `doc` 列明写零改动 |
| 模型声明 | `.dev-team/architecture/graph/model/06-frontend.toml` | 零改动 | 拓扑零改动 |

### 模块 `Desktop.Views.Changes`

- **入口**：**未声明**（模型 `entry` 省略，`resolvedEntry = { path: null, absence: "undeclared" }`；本相位不补、不按语言约定推定）
- **覆盖**：`./packages/desktop/src/views/changes/`（单条）
- **修改意图**：`内部实现`（公开面零变化；仅测试夹具随 `ArchiInterfaceAsset` 必填字段编译随动）
- **对齐说明**：proposal `### 涉及模块` 未列本模块；`archi_resolve` 把 `packages/desktop/src/views/changes/change-detail-view.test.tsx` 归属为 `Desktop.Views.Changes`（`path = ./packages/desktop/src/views/changes/` 最长前缀，不在任何子元素覆盖内）⇒ 以模型归属补分组，**显式登记**（不是静默扩大范围）。改动不是新行为、不是新测试用例：`reexportedAs` 成为必填字段后，`ArchiInterfaceAsset` 对象字面量不补即红。

**新增文件**

<!-- 零新增。 -->

**修改文件**

| 路径 | 修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src/views/changes/change-detail-view.test.tsx` | **同批随动（编译）**：`interfaceAsset()` 夹具（`ArchiInterfaceAsset` 九字段）补 `reexportedAs: []` | `interfaceAsset(): ArchiInterfaceAsset` 返回标注 ⇒ 缺必填字段 TS2741；`moduleDetailOf`（`:171` 引用）随之带出。新用例归测试相位 |

<!-- 公共函数 / API：本模块零导出函数变化（该文件为测试文件，无生产导出）。 -->

<!-- 类型定义：本模块零类型新增 / 修改（夹具随必填字段，无类型定义）。 -->

**契约资产**

<!-- 本模块 `api = declared` 但 `Views/Changes.schema.json` 不在盘（历史缺失；本变更不补——接口面留白 / 无可用契约），模块文档 `Views/Changes.md` 亦不在盘；proposal 未涉及，零改动。模型声明 `06-frontend.toml` 零改动（拓扑零改动）。 -->

### 模块 `Desktop.GeneratedBindings`

- **入口**：`none`（模型声明 `entry = "none"`，生成面即本模块的产出）
- **覆盖**：`./packages/desktop/src/types/generated/`（单条）
- **修改意图**：`修改行为`（出线 DTO 面新增类型 + 字段；`api = none` 无接口定义）

**新增文件**

<!-- 零新增：两份既有生成物再生。 -->

**修改文件**

| 路径 | 修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src/types/generated/bindings.ts` | `pnpm bindings:export` 重生成：新增 `export type ArchiReexportAlias = { name: string; element: string; alias: string }`；`ArchiInterfaceAsset` 增 `reexportedAs: ArchiReexportAlias[]`（字段序在 `abstract` 之后） | **生成物**：MUST NOT 手改 |
| `packages/desktop/src/types/generated/bindings.zod.ts` | 同上重生成：`ArchiReexportAliasSchema` 具名 schema + `reexportedAs` 字段 schema（挂 `archi_module` 的 `resultSchemas` 可达链） | 同上；`bindings.zod.check.ts` 零改动（编译桩随产物自动受检） |

<!-- 公共函数 / API：本模块零函数导出变化（纯生成类型面）。 -->

**类型定义**

| 类型名 | 所在文件 | 新增 / 修改 | 说明 | 契约处置 |
|---|---|---|---|---|
| `ArchiReexportAlias` | `packages/desktop/src/types/generated/bindings.ts`（生成物） | 新增 | `{ name: string; element: string; alias: string }` | 随 DTO 再生（无本模块接口定义） |
| `ArchiInterfaceAsset` | 同上（生成物） | 修改 | 增 `reexportedAs: ArchiReexportAlias[]` | 同上 |

**契约资产**

<!-- 本模块 api = none，无接口定义 / 文档；模型声明零改动。 -->

### 模块 `Desktop`

- **入口**：**未声明**（模型 `entry` 省略；不补、不推定）
- **覆盖**：`./packages/desktop/src/`（单条）
- **修改意图**：`内部实现`（公开面零变化；仅测试夹具 / 键序断言随 `ArchiInterfaceAsset` 必填字段编译随动）
- **对齐说明**：proposal `### 涉及模块` 未列 `Desktop`；`archi_resolve` 把下列两文件归属为 `Desktop`（最长前缀 `./packages/desktop/src/`，不在任何子元素覆盖内）⇒ 以模型归属重分组，**显式登记**（不是静默扩大范围）。两处改动不是新行为、不是新测试用例：`reexportedAs` 为必填字段后，TS 对象字面量与 zod 键序断言不补即红。

**新增文件**

<!-- 零新增。 -->

**修改文件**

| 路径 | 修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src/app.test.tsx` | **同批随动（编译）**：`interfaceAsset()` 夹具（`ArchiInterfaceAsset` 九字段）补 `reexportedAs: []` | `interfaceAsset(): ArchiInterfaceAsset` 返回标注 ⇒ 缺必填字段 TS2741 |
| `packages/desktop/src/lib/ipc-contract.test.ts` | **同批随动**：`interfaceAsset()` 助手补 `reexportedAs: []`；`ArchiInterfaceAssetSchema.shape` 键序断言追加 `'reexportedAs'`（第 10 键，序在 `abstract` 之后）；`ArchiReexportAliasSchema` 新断言归测试相位 | 键序断言与 zod 输出必红（既有用例同批修，不新增用例） |

<!-- 公共函数 / API：本模块零导出函数变化（两文件均为测试文件，无生产导出）。 -->

<!-- 类型定义：本模块零类型新增 / 修改（夹具随必填字段，无类型定义）。 -->

**契约资产**

<!-- 本模块无接口定义（schema 缺席）与文档在案，proposal 未涉及；零改动。 -->

### 模块 `Backend.Shell`

- **入口**：`packages/desktop/src-tauri/src/lib.rs`
- **覆盖**：`./packages/desktop/src-tauri/src/`（单条）
- **修改意图**：`内部实现`（公开面零变化；仅测试模块内 AC-8 出线清单 / 字段断言随 `ArchiInterfaceAsset` 新必填字段与出线新类型随动）
- **对齐说明**：proposal `### 禁止修改模块` 把 `Backend.Shell` 列为禁改；**Q1 已裁决 (A)**（见「待决问题」Q1 裁决留痕）：`bindings/mod_test.rs` 立为 AC-8 的唯一窄例外——从「禁止修改文件」排除、以模型归属入变更清单（本组，模块组 7），显式登记、非静默纳入。该文件在 `#[cfg(test)] mod mod_test;` 测试模块内，本模块**零生产代码改动**（IPC 命令面零变化）；其余 49 个 `src-tauri/src/**` 文件仍逐字零改动。

**新增文件**

<!-- 零新增。 -->

**修改文件**

| 路径 | 修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/src/bindings/mod_test.rs` | **同批随动（AC-8 既有断言；Q1 裁决 (A) 唯一窄例外）**：① `DTO_TYPES` 按字典序在 `"ArchiModuleDetail"` 与 `"ArchiRelation"` 之间插入 `"ArchiReexportAlias"`（非尾部追加，首锚 `ActivePhase` / 尾锚 `FileCoverageView` 不动）；② `ARCHI_DTO_TYPES: [&str; 25]` → `[&str; 26]` 同位置插入 `"ArchiReexportAlias"`；③ `dto类型清单零补录_条目数与首尾锚持衡` 的 `DTO_TYPES.len()` 断言 `120` → `121` 与文案注释同改；④ `archi三资产四类型逐名出线` 的 `field_names(&interface)` 九键断言（`:2291`）补 `"reexportedAs"` 为第 10 键（序在 `"abstract"` 之后）并同改「接口面九键」文案；其余逐字不变（`archi接口资产categories字段出线` 的相对位次断言 `reexports < categories < abstract`、`生成物_关系详情类型紧随关系类型在册` 的 `ArchiRelation → ArchiRelationDetail` 相邻断言均不受插入影响） | AC-8 清单守卫不随动即红：`:1248` 的 `for dto in DTO_TYPES` 与产物逐名命中会 panic「产物缺出线类型」，`:2291` 九键断言与新生成物十键不符；长度断言 / `[&str; 25]` 定长声明与出线类型强耦合 |

<!-- 公共函数 / API：本模块零导出函数变化（该文件为测试文件，无生产导出）；本变更零 IPC 命令面改动（COMMAND_NAMES / COMMAND_WRAPPERS / ARCHI_COMMANDS 零变化）。 -->

<!-- 类型定义：本模块零类型新增 / 修改（测试断言随出线产物，无类型定义）。 -->

**契约资产**

<!-- 本模块 `api = declared` 但 `Shell.schema.json` 不在盘（历史缺失；本变更不补——接口面留白 / 无可用契约），模块文档 `Shell.md` 亦不在盘；proposal 未涉及，零改动。模型声明 `04-backend-shell.toml` 零改动（拓扑零改动）。 -->

### 无归属

| 路径 | 说明 | 原因 |
|---|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | 契约资产（接口定义）修改——**本相位已落**（明细见 `Backend.Core.Archi` 的契约资产表） | 不在任何元素的 `path` 覆盖范围：`.dev-team/**` 全模型零覆盖 |
| `openspec/changes/rust-reexport-alias-materialization/proposal.md`、`design.md`、`tasks.md`、`explore.md`、`specs/**` | change 自身资产（本相位写 `design.md` / `tasks.md`） | 同上：`openspec/**` 在 `config.json.exclude`，零元素覆盖 |
| `packages/desktop/package.json` | `version` `0.7.97` → `0.7.98`（唯一改动键） | 不在任何元素 `path` 覆盖范围（`Desktop` 覆盖 `./packages/desktop/src/`，`package.json` 在其外） |

### 配置

| 配置键 | 所在文件 | 新增 / 修改 | 值类型 | 默认值 | 说明 |
|---|---|---|---|---|---|
| `version` | `packages/desktop/package.json` | 修改 | `string` | `"0.7.97"` → `"0.7.98"` | 每个 desktop 源改动 +1 patch（AC-9）；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随（字节不变）；`src-tauri/Cargo.toml` 的 `version = "0.1.0"` 行 MUST NOT 随动 |

> 本变更零新增 / 零修改运行期配置键：`.dev-team/architecture/config.json` 的 `ignore` / `exclude` 逐字不动（三条 `apiRelationMismatch` 豁免留档，**MUST NOT** 当本轮已解）；`src-tauri/crates/core/config/config.schema.json` 零改动。

### 禁止修改文件

`### 禁止修改模块` 经 `archi_detail` 覆盖范围翻译（**以下文件 MUST NOT 进入变更清单**）：

| 禁止修改模块 | 覆盖范围（模型读数） | 翻译出的文件 |
|---|---|---|
| `Backend.Core.Orchestration` | `./packages/desktop/src-tauri/crates/core/orchestration/` | `packages/desktop/src-tauri/crates/core/orchestration/src/ask.rs`、`ask_test.rs`、`control.rs`、`control_test.rs`、`decision.rs`、`decision_test.rs`、`finish.rs`、`finish_test.rs`、`lib.i.rs`、`lib.rs`、`notify.rs`、`notify_test.rs`、`port.rs`、`port_test.rs`、`prompt.rs`、`prompt_test.rs`、`run_history.rs`、`run_history_test.rs`、`snapshot.rs`、`snapshot_test.rs`、`state.rs`、`state_test.rs`、`steps.rs`、`steps_test.rs`、`transcript.rs`、`transcript_test.rs`、`verdict.rs`、`verdict_test.rs`、`walker.rs`、`walker_test.rs`（30 文件） |
| `Backend.Infra.ArchiRuntime` | `./packages/desktop/src-tauri/crates/infra/archi/` | `packages/desktop/src-tauri/crates/infra/archi/src/api_artifacts.rs`、`api_artifacts_test.rs`、`lib.i.rs`、`lib.rs`、`lib_test.rs`、`report.rs`、`report_test.rs`、`runner.rs`、`runner_test.rs`（9 文件） |
| `Backend.Shell` | `./packages/desktop/src-tauri/src/` | **49 文件**（`bindings/mod_test.rs` 已按 Q1 裁决 (A) 排除出禁令、入变更清单 `### 模块 Backend.Shell`）：`bindings/{mod.rs, zod.rs, zod_test.rs}`、`commands/**`（agents / archi / atomic / change_flow / changes / config / db / env / exec / explores / fs / mod / notifications / stats / store_task / updater / watch / workspaces 及测试）、`env.rs`、`env_test.rs`、`lib.rs`、`lib_test.rs`、`main.rs`、`selfcheck.rs`、`selfcheck_test.rs`、`shutdown.rs`、`shutdown_test.rs` |

> **Q1 裁决留痕（已裁决 (A)，不再待决）**：AC-8 要求 `bindings/mod_test.rs` 的 `DTO_TYPES` / `ARCHI_DTO_TYPES` 各 +1，且 `:2291` 九键断言（`archi三资产四类型逐名出线` 的 `field_names(&interface)`）在 `reexportedAs` 出线后必红，而该文件在 `Backend.Shell` 覆盖内。裁决 (A)：`bindings/mod_test.rs` 立为**唯一窄例外**——从本表排除并纳入变更清单（`### 模块 Backend.Shell`），改动面限于清单 +1（按字典序插入）/ 长度断言 / 十键断言与其文案；其余 49 个 `src-tauri/src/**` 文件仍逐字零改动。
>
> 上游确认但本轮零改动的文件（同为禁止修改模块内的参照面，不进清单）：`orchestration/src/lib.rs` 的注释样板、`orchestration/src/ask.rs` / `finish.rs` 的 `validate` / `description` / `parameters`（第二轮「如实声明既有导出」）、Orchestration 的接口契约 `Orchestration.schema.json`（本轮不补）。

### 零改动面（明示，便于收口核对）

- `src-tauri/**` 除上列修改文件外零改动（含 `crates/core/archi/src/api/paths.rs`、`api/emit/mod.rs`、`api/render.rs`、`api/extract/ts.rs`、`api/extract/mod.rs`、`drift/fact.rs`、`drift/mod.rs`、`drift/config.rs`、`lib.rs`、`crates/infra/agent/src/sdk/archi_tool.rs`、`sdk/mount.rs`、`crates/infra/archi/**`、`src-tauri/src/**`（除 `bindings/mod_test.rs`——Q1 裁决 (A) 窄例外，见模块 `Backend.Shell`）、`src-tauri/Cargo.toml` `version = "0.1.0"` 行）；
- `.dev-team/architecture/graph/model/*.toml`（拓扑零改动）；`.dev-team/architecture/config.json`（三条 ignore 留档不动，**MUST NOT** 当作本轮已解）；`.dev-team/architecture/models/**` 除 `Backend/Core/Archi.schema.json` 外零改动（`Archi.md` / `AgentRuntime.md` / `Views/Architecture.md` / `AgentRuntime.schema.json` / `Views/Architecture.schema.json`）；
- `packages/desktop/src/views/architecture/lib/surface-usage.ts`、`surface-items.ts`、`interface-snippet.ts`、`components/dashboard/architecture-node.tsx`、`hooks/use-archi-module.ts`、`components/dashboard/use-file-text.ts`；
- `packages/desktop/src/types/generated/bindings.zod.check.ts`；`packages/desktop/src-tauri/tauri.conf.json`（`"version": "../package.json"` 跟随不改）；
- `crates/core/archi/tests/corpus/**`（语料中无 `pub use … as` / 内联 `mod` 形态，金样零漂移）。

## 数据模型 (Data Model)

| 模型 | 字段（要义） | 关系 | 持久化 |
|---|---|---|---|
| `Collected`（`api/extract/rust.rs`，私有） | `symbols`（既有） / `glob_types` / `traits` / `impls` + 新增 `modules: BTreeMap<String, ModuleEntry>` / `use_facts: Vec<UseFact>` / `boundary_symbols: BTreeMap<String, Vec<ApiSymbol>>` | `modules.*.direct` = `symbols` 下标；`use_facts[].module` = `modules` 键；`boundary_symbols` 与 `symbols` 隔离（永不进导出集） | 无（单次抽取内存态） |
| `ModuleEntry`（私有） | `direct: Vec<usize>` / `reachable: bool` / `in_test: bool` / `file: String` | 物化 visibility 的输入（`module.reachable`） | 无 |
| `UseFact`（私有） | `module: String` / `reachable: bool` / `in_test: bool` / `public: bool` / `segments: Vec<String>` / `local: String` / `renamed: bool` | `resolve_aliases` 的输入；`renamed == false` 不物化 | 无 |
| `OpReexport`（`api/contract.rs`；`$defs.OpReexport` 镜像） | `target_fqn: String` / `op: String` | `Contract.op_reexports` 的值；`ContractOp.reexport` 的载荷 | 无（投影内存态） |
| `Contract`（`api/contract.rs`；`$defs.Contract` 镜像） | 既有九字段 + `op_reexports: BTreeMap<String, OpReexport>` | `ops` 含 reexport `ContractOp`；`public_surface[k] = Function` | 无 |
| `ContractOp` | `id: String` / `line: u32` / `signature: Value` + `reexport: Option<OpReexport>`（reexport 键 `signature` 恒 `{}`） | 由 `properties` 声明序投影 | 无 |
| `ArchiReexportAlias`（`dto.rs`；出线 DTO；`$defs.ArchiReexportAlias`） | `name: String`（本元素内名） / `element: String`（再导出方 FQN） / `alias: String`（再导出名） | `ArchiInterfaceAsset.reexportedAs` 元素；`(name, element, alias)` 字典序 | 无（一次投影值） |
| `ArchiInterfaceAsset`（`dto.rs`；`$defs.ArchiInterfaceAsset`） | 既有九字段 + `reexported_as: Vec<ArchiReexportAlias>`（线名 `reexportedAs`，声明序在 `abstract` 之后） | `ops` 语义扩到 `x-function ∨ op reexport`；`present = false` ⇒ 空数组 | 无 |
| `InterfaceItemDetail`（前端 `interface-detail.ts`） | 联合新增 `{ kind: 'function-ref'; name: string; target: string }` | `interfaceItemDetail` 产物 → 抽屉属性页签 | 无 |
| `ApiItemDrawerProps`（前端 `api-item-drawer.tsx`） | 既有七字段 + `reexportedAs: ArchiReexportAlias[]` | `ApiPanel` → `ApiItemDrawer` | 无 |

**持久化与落盘**：零数据库 schema 变化；唯一落盘 = 契约资产（`.dev-team/architecture/models/Backend/Core/Archi.schema.json`，手写真相）与生成物（`lib.i.rs` 经 `archi_contract(generate)`；`bindings.ts` / `bindings.zod.ts` 经 `bindings:export`）——均非运行期数据。

## 路由 / API 设计

<!-- 不涉及：零新 IPC 命令（`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 零变化）、零 HTTP 端点、零 CLI 子命令；agent 工具面零新工具、零新 action（`archi_detail` 响应字段随 `ArchiModuleDetail` 自动到场；`archi_contract` / `archi_element` / `archi_relation` 参数面不变）。 -->

## 依赖 (Dependencies)

| 类别 | 依赖 | 用途 |
|---|---|---|
| 运行时 | 无新增 | `syn`（既有：Rust 抽取，含边界文件解析）、`serde_json`（既有：schema 读写与投影）、`specta::Type`（既有：`ArchiReexportAlias` 出线 derive） |
| 前端 | 无新增 | React / `@/components/ui` / 既有 `useFileText`（`read_file`）与生成绑定类型 |
| 构建 / 生成 | 无新增 | `archi_contract(action = "generate")`（已用）、`pnpm bindings:export`（实现相位用） |
| 测试 | 无新增 | 既有 `cargo test` / `vitest` / `zod` |

## 待决问题 (Open Questions)

**Q1 · AC-8 与 `禁止修改模块 Backend.Shell` 相撞 —— 已裁决 (A)（不再是待决项）**

- **裁决：取 (A)**。`packages/desktop/src-tauri/src/bindings/mod_test.rs` 立为 AC-8 的**唯一窄例外**：从 `### 禁止修改文件`（`Backend.Shell` 行）排除，以模型归属入变更清单（`### 模块 Backend.Shell`，模块组 7、修改意图 `内部实现`）。改动面限定为：`DTO_TYPES` 按字典序在 `"ArchiModuleDetail"` 与 `"ArchiRelation"` 之间插入 `"ArchiReexportAlias"`（`Ree` 的 `e` < `Rel` 的 `l`）；`ARCHI_DTO_TYPES: [&str; 25]` → `[&str; 26]` 同位置插入；`dto类型清单零补录_条目数与首尾锚持衡` 的 `DTO_TYPES.len()` 断言 `120` → `121` 与文案同改（首锚 `ActivePhase` / 尾锚 `FileCoverageView` 不动）；`:2291` `archi三资产四类型逐名出线` 的 `field_names(&interface)` 九键断言补 `"reexportedAs"` 为第 10 键（序在 `"abstract"` 之后）并同改「接口面九键」文案。其余 49 个 `src-tauri/src/**` 文件仍逐字零改动（无生产代码改动、IPC 命令面零变化）。
- 下游：`tasks.md` Step 9 的该步已从条件项转为**无条件步骤**；测试相位在 `Backend.Shell` 章节补该文件相关断言；实现相位按该步执行。
- 背景（存档）：`DTO_TYPES` / `ARCHI_DTO_TYPES` 清单在 `packages/desktop/src-tauri/src/bindings/mod_test.rs`（`:269` / `:2029`，`DTO_TYPES.len()` 断言 `:1370` 为 120、`ARCHI_DTO_TYPES: [&str; 25]`、`:2291` 九键断言）；`archi_resolve` 归属 = `Backend.Shell`（`path` 覆盖 `./packages/desktop/src-tauri/src/`）；proposal `### 禁止修改模块` 把 `Backend.Shell` 列为禁改（理由「IPC 命令面零改动；`src-tauri` 壳零规则」）。不改该文件则清单守卫必红（`:1248` `for dto in DTO_TYPES` 与产物逐名命中 panic、`:2291` 九键断言与新生成物十键不符），与 AC-8 及 `desktop-ipc-type-bindings` spec 的「清单守卫同批随动」直接冲突；(B) 改 AC-8 的口径不采纳。

**Q2 · 接口定义写入相位：proposal 写「实现相位落 `.schema.json`」，本相位已落并刷新生成物（需确认）**

- 事实：proposal `### 涉及模块` 的 `Backend.Core.Archi` 行 `api` 列写「接口定义形状由实现相位落 `.schema.json`，本相位不写」；本相位规程要求「接口定义与模块文档同批写完，生成物调 `archi_contract(action = "generate")` 刷新」「`design.md` 新增 / 修改的类型条目必须同批写进接口定义」。
- 本相位已落（见文首）：`Archi.schema.json` + `lib.i.rs` 再生；`archi_check` 复读 `apiErrors` 空、`artifacts` 三列空（`cargo check -p archi --all-targets` 通过）。除 proposal 所列 `$defs.ArchiReexportAlias` + `ArchiInterfaceAsset.reexportedAs` 外，另同步了 4 处 `$defs` 内部定义镜像（`Contract.op_reexports` / `ContractOp.reexport` / `OpReexport` / `ArchiApiFindingKind.apiRefMissing` 描述句）——不同步则 schema 镜像与手写类型形状两套说法。
- 请确认默认保留（本相位已落）；若要求严格按 proposal 推迟到实现相位，回退 `Archi.schema.json` 与 `lib.i.rs` 到基线即可（design 的条目与 AC-6 / AC-8 结论不变，只是落地相位后移）。
