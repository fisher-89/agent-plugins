# 测试设计: archi-named-array-type-export

> **输入**: `proposal.md`（`### 涉及模块` 2 组 + `### 禁止修改模块` 4 组 + AC-1…AC-9 + 决策表 + 风险表）、`design.md`（C1–C7、变更清单 2 个模块分组 `Backend.Core.Archi` / `Desktop.GeneratedBindings` + `### 无归属` + `### 禁止修改文件` +「公共函数 / API」表（空）+「类型定义」表（仅 `ArchiInterfaceAsset`）+「crate 内面改动（非契约面）」小节 + Q1–Q4 + 数据模型 + 依赖）、三份 delta spec（`desktop-archi-api` / `desktop-archi-agent` / `desktop-ipc-type-bindings`，各含 `#### Scenario:`）、`tasks.md`。
> **回溯重做（T14 对齐后 · 上一轮重做点）**: 上一版把 `validate_schema` / `verify_defs` / `container_shape` / `def_shape` / `rust::render` / `ts::render` / `Layer` 标为新增 / 修改列入「公共函数 / API」「类型定义」两表，而 `Archi.schema.json` 在盘且非空（9 op / 157 `$defs` / `properties` 45 键）⇒ 被判一致性缺口。本版 `design.md` 已按「无契约增量口径」对齐：两表只留与接口协议**同名 / 同签名 / 同类型**的契约面条目（公共函数 / API 表**空**；类型定义表仅 `ArchiInterfaceAsset` 一行、类型形状零变化），crate 内面条目移入「crate 内面改动（非契约面）」逐条写明原因；**契约面零增量**（`Archi.schema.json` 逐字不动）。本测试设计据此**按有效契约逐条派生**：测试面 = `archi_detail` 返回的 **9 个 op + 157 个具名类型**（`reexports = []`，零纯引用条目），逐条进 `#### 待测功能` 并在 `#### 用例` 至少有一行覆盖；crate 内面改动的行为用例另按 `design.md` C1–C5 与 spec 现行设计给出（测试对象列写 crate 内面标识符，**不混入待测功能条目**）。
> **回溯重做（test-execution 后 · 本轮订正点）**: 上一轮测试执行 4 项 rust 失败（覆盖率缺失是 nextest 退出 100 的连带，用例修好即采集）均为测试面缺陷，本版据此订正三处：① `validate_schema` 条目层容器违例行把 `{"type":"array","required":["a"]}` 误归适用性族——spec 明写无 `properties` 的 `required` 由既有 `required ⊆ properties` 闭合闸先拒（不重复判、先于 `verify_defs`），该例改记为闭合闸文案（pointer `$defs.T.required[0]`），适用性族的 `required` 错配例改走值位；② 补既有夹具随动行——`verify_defs值位type值域` 与 `verify_defs值位四个下行口` 的 `$defs.T` 夹具带 `properties` 缺 `type:"object"`，新适用性表下须补 `"type":"object"` 才抵达被测值位；③ `dto` 三段透传行明确 `types` 按 `$defs` 声明序（`Tags` 先于 `Labels` ⇒ `["Tags", "Labels"]`），非字典序。
> **范围**: 只设计单元测试范围、测试面、断言口径与 Mock 策略；不写测试命令细节、不做静态检查、不产出评估结论、不写覆盖率归因。
> **性质**: 契约面开放条目层具名容器（`$defs` 条目层 `array` / `map`）+ 结构键适用性表（条目层与值位同判、值形状仅条目层）+ 两个新值位根（R6 / R7）+ Rust newtype 元组结构体 / TS 类型别名产物 + `def_shape` 八臂与 `categories` 八键 + `dto.rs` 文档列举随动 + `Archi.md` 一句改口（C7，dev-design 已落盘）。拓扑零改动、契约面零增量（`Archi.schema.json` 零改动、零新 op、零 `$defs` 类型形状变化）、零新 IPC 命令、零前端改动。
> **测试框架与测区（实测）**:
> - 后端 Rust workspace（`crates/core/archi`）：crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块尾部 `#[cfg(test)] mod <名>_test;` 挂载（`api/mod.rs` 挂 `api/{check,contract,diff,mod,paths,render,schema}_test.rs`；`api/emit/mod.rs` 挂 `emit/{mod,rust,ts}_test.rs`；`lib.rs` 挂 `lib_test.rs` / `dto_test.rs` 等）；集成面落 `tests/{golden_test,vocabulary_test,perf}.rs`。断言一律 `assert!` / `assert_eq!` 带中文失败消息；中文测试函数名由 `#![cfg_attr(test, allow(non_snake_case))]` 放行；`core/archi` 无 `tempfile` dev-dep，需临时根时用 `std::env::temp_dir()` 自建 RAII `TempDir`（`TempDir::new(tag)` / `write(relative, content)` 形态）；源码自证用 `include_str!`（`schema_test.rs` 的 `include_str!("schema.rs")`、`mod_test.rs` 的 `include_str!("mod.rs")`、`dto_test` 家族同款）；生成物语料金样由 `tests/golden_test.rs` 的 `EMIT_CASES` 单点登记 + `tests/corpus/emit/<case>/{models,contracts,expected}` 驱动，`DESKTOP_GOLDEN_REWRITE=1` 为显式重写闸（快照不参与判定）。测试文件扩展名 `.rs`。
> - 前端 `packages/desktop/src`（仅观察面）：`vite-plus/test`（`vp test`），`*.test.ts` / `*.test.tsx`，`src/lib/ipc-contract.test.ts` 以 `readFileSync` 读 `src/types/generated/bindings.ts` 与 zod schema 断言形状——本变更零前端改动，既有测试原地复跑。
> **契约资产核对（`design.md` 变更清单，模块模式）**:
> - `Backend.Core.Archi`：接口定义 `.dev-team/architecture/models/Backend/Core/Archi.schema.json` **在盘且可解析**（189 677 B）：**9 个 op**（`is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` / `load_config`）+ **157 个 `$defs` 具名类型**（`archi_detail` 接口面读数：34 `enum` + 123 `object`/无形状占名条目；`reexports = []` 无纯 `$ref` 别名；`properties` 45 键 = 9 op + 36 类型导出 `$ref`），**本批零改动**（AC-8 / Q2：`.schema.json` 逐字不动）；模块文档 `Archi.md` 在盘（27 293 B / 283 行），**dev-design 相位已改一句**（C7：`契约面` 段「数组与 map 没有具名落点，只出现在值位」→ 条目层六值 + 具名容器 array / map 落点 + 结构键适用性两层同判 + 值形状只在条目层），实现相位零改动；生成物 `crates/core/archi/src/lib.i.rs` 在盘、不重生成（源未变，`archi_contract(generate)` 幂等零写）；模型声明 `.dev-team/architecture/graph/model/*.toml` 零改动（拓扑零改动）。
> - `Desktop.GeneratedBindings`：`api = none`（接口定义不在盘、无契约面）；`entry = "none"`（`resolvedEntry = { path: null, absence: "disabled", problem: null }`，模型显式声明无入口）；生成物 `bindings.ts` / `bindings.zod.ts` 经 `pnpm run bindings:export` 再生（本批仅 `bindings.ts` 的 `ArchiInterfaceAsset` 文档注释行随 `dto.rs` 文档列举随动，类型形状与 `bindings.zod.ts` 零差异）；生成物**不进**待测功能取数面。
> - `### 无归属`：`Archi.schema.json` 零改动 / `Archi.md` 一句改口（C7，dev-design 落盘）由 `Backend.Core.Archi` 章契约资产同源读盘核对行承接（不另立文件级章节）；`packages/desktop/package.json`（`version` `0.7.99` → `0.7.100`）、`openspec/specs/{desktop-archi-api,desktop-archi-agent,desktop-ipc-type-bindings}/spec.md`（归档合并 `categories` 六键 → 八键）、`openspec/changes/**` 文稿属文件读数与规格文本 ⇒ 无单测路径（`## 不可测试项 4`）。
> - `### 禁止修改文件`（4 组：`Backend.Infra.AgentRuntime` / `Backend.Infra.ArchiRuntime` / `Backend.Shell` / `Desktop.Views.Architecture`）：全部零 diff、零测试单元（`## 不可测试项 6`）。
> **一致性核对（契约面 ⇄ `design.md`，过程 3）**:
> - `Backend.Core.Archi`：**通过**。契约在盘、可解析且非空（9 op / 157 具名类型 / `properties` 45 键）。design「公共函数 / API」表为空（零契约面公共函数增量）、「类型定义」表唯一一行 `ArchiInterfaceAsset` 在契约 `$defs` 中**同名同类型**（仅 `dto.rs` 类型级文档文字随动，类型形状 `categories: Record<string, number>` 零变化）；反向核对：接口定义本次新增 / 修改条目 = **0 条**（9 op 与 157 `$defs` 零增删、零签名 / 类型变化，`Archi.schema.json` 逐字不动），与 design「契约面零增量」一致。⇒ 测试面取**有效契约**（`archi_detail` 接口面），逐条映射 9 op + 157 具名类型；design「crate 内面改动（非契约面）」的 7 个函数（`validate_schema` / `verify_defs` / `container_shape` / `def_shape` / `rust::render` / `ts::render` / `rust::scalar_type` 删除）与 2 个私有类型（`Shape` / `Layer`）不属契约 op / 具名类型，**不入 `#### 待测功能`**，其行为条件按 design C1–C5 与 spec 进 `#### 用例`（测试对象列直接写该 crate 内面标识符）。唯一文字滞后者是契约 `$defs.ArchiInterfaceAsset.description` 仍列六形状（design Q2 已登记后续债、本批不动）——不是 op / 具名类型不一致，不阻断按契约派生，登记 `## 不可测试项 1`。
> - `Desktop.GeneratedBindings`：`api = none`、`entry = "none"` ⇒ 无有效契约，双向核对不适用；修改意图 `纯重构`（公开面不变）⇒ 无测试变更（三件套见 `## 不可测试项 3`）。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**:

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Core.Archi`（`kind = package`、修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | **有效契约**（`Archi.schema.json` 在盘、可解析、非空：9 op + 157 具名类型；与 `design.md` 两表一致性核对通过）⇒ 测试面 = 接口定义的 op / 具名类型；变更行为条件取 design C1–C5 / spec 的 `#### Scenario:` | **模块级（恰一个章节）** | 入口同级 `…/core/archi/src/lib_test.rs`（既有，回归锚 + 契约面逐条在案断言）+ 既有 sidecar / 集成面：`…/src/api/schema_test.rs`（改 + 新）、`…/src/api/mod_test.rs`（改 + 新）、`…/src/dto_test.rs`（改 + 新）、`…/src/api/emit/rust_test.rs`（改 + 新 + 源码锚）、`…/src/api/emit/ts_test.rs`（新 + 回归）、`…/tests/golden_test.rs`（新 corpus emit case + 回归） |
| `Desktop.GeneratedBindings`（`kind = module`、`entry = "none"`、`api = none`、修改意图 `纯重构`） | `resolvedEntry = { path: null, absence: "disabled", problem: null }`（模型显式声明无入口，合法终态） | 无契约面；公开面不变（`bindings.ts` 仅 `ArchiInterfaceAsset` 文档注释行随 `dto.rs` 文档列举随动；类型形状与 `bindings.zod.ts` 零差异；零新 DTO 类型 / 零新命令） | **无测试变更**（`纯重构`，公开面不变；三件套见 `## 不可测试项 3`） | 无落点（不设模块级章节、不设文件级章节） |
| `### 无归属`（`Archi.schema.json` / `Archi.md` / `package.json` / `openspec/specs/**` / `openspec/changes/**`） | — | 无 | **无测试单元**：`Archi.schema.json` / `Archi.md` 由 `Backend.Core.Archi` 章「契约资产同源」读盘核对行承接（契约资产，不设文件级章节）；版本行与规格文本属文件读数（`## 不可测试项 4`） | — |
| `### 禁止修改文件`（4 组） | — | 无 | **无测试单元**（零改动面；`## 不可测试项 6`） | — |

> **测试面与落点的唯一表达**: 入口已声明模块 `Backend.Core.Archi` **恰一个**模块级章节，右侧首项为入口同级 `lib_test.rs`，其余为本批改动 / 新增用例的既有 sidecar 与集成面（共 7 份）；模块内文件（`api/schema.rs` / `api/mod.rs` / `dto.rs` / `api/emit/rust.rs` / `api/emit/ts.rs` / `lib.i.rs` 等）**MUST NOT** 另立文件级章节，登记在 `## 间接覆盖`。`Desktop.GeneratedBindings` 为 `纯重构`（公开面不变）⇒ 无测试变更、零章节、零落点（`## 不可测试项 3`）；本变更**零文件级章节**、零模块级降级。
> **测试面口径补充**: `#### 待测功能` 逐条取自 `Archi.schema.json` 的接口面（9 op + 157 具名类型，`archi_detail` 读数），不由 grep 源码导出声明替代、不虚构条目；**用例条件**取 `design.md`（C1–C7、Q1–Q4、数据模型、变更清单、风险表）与三份 delta spec 的 `#### Scenario:`——不把接口定义复述当作行为来源。`lib.i.rs` / `bindings.ts` / `bindings.zod.ts` 等生成物**不进入**待测功能取数面，只在**用例观察面**被读（`fs::read_to_string` / `include_str!` / 响应 JSON）。**既有断言随动补面（design C5 未列、由判据与失败面必然推导）**：`rust_test.rs` 的 `render良性对照仍产自动构造器` 第三例（`{"type":"object","additionalProperties":{"type":"string"}}` 现断言产 `impl Item { pub fn new() … }`）随 `is_zero_field_object` 收紧必翻面为「不产构造器」，已列入 `rust::render` 用例行；`tests/golden_test.rs` 的 `生成物语料目录与登记面互为镜像` 的 `registered.len() == 4` 随新 corpus emit case 必改 4 → 5，已列入跨模块组合行；`schema_test.rs` 的 `verify_defs值位type值域` / `verify_defs值位四个下行口` 的 `$defs.T` 夹具带 `properties` 缺 `type:"object"`，新适用性表下须补 `type:"object"` 才抵达被测值位（已列入 `verify_defs` 夹具随动行）；`dto_test.rs` 的容器三段透传断言 `types` 按 `$defs` 声明序（`Tags` 先于 `Labels` ⇒ `["Tags", "Labels"]`），非字典序（已列入 dto 三段透传行）。
> **迭代类型词汇**: `新增`（本变更引入的断言面）/ `修改`（既有断言换面、同批随动或文案随动）/ `回归`（断言语义不变的对照与零改动反向锚）。**路径类型词汇**: `正向` / `边界` / `异常` / `回归`。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 9 条 AC（AC-1…AC-9）；每条都必须在此出现；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **条目层容器校验**：`{"$defs":{"T":{"type":"array","items":{"type":"string"}}}}` 与 `{"$defs":{"T":{"type":"object","additionalProperties":{"type":"string"}}}}` 过写闸与装载校验；`properties` 写同名镜像 `$ref` 过 `verify_mirror`；`items` 缺失、`type` 缺失或与成员键错配、`additionalProperties: false`、条目层 `properties` ∧ `additionalProperties`、`type:"array"` + `properties`、`type:"object"` + `items` 均 `ApiError` 且零落盘（文案点名 pointer + 族别 + 出路）；条目层 `type:"null"` 与 `["object","null"]` 仍 `ApiError`；`x-class` + `additionalProperties` 仍命中「与类语义互斥」、`x-class` + `items` 命中骨架文案 | `Backend.Core.Archi`（模块级：`api/schema_test.rs` 改 + 新 `validate_schema` / `verify_defs` 行；契约面 `ApiError` / `Contract` 条目行） |
| AC-2 | **适用性表两层同判**：`{"type":"string","properties":…}` 条目层与值位均拒；`oneOf` / `anyOf` 与同层结构键（`type` / `properties` / `required` / `items` / `additionalProperties`）并存两层均拒，`description` / `default` 可并存；值位可空联合 `{"anyOf":[X,{"type":"null"}]}` 与既有 18 处 `{"type":["array","null"],"items":…}` 不误伤（按非 `null` 项归一） | `Backend.Core.Archi`（模块级：`api/schema_test.rs` 新 `verify_defs` / `verify_key_applicability` / `Layer` / `normalized_type` 行） |
| AC-3 | **新值位根与全深度面**：`allOf` 写进 `$defs.T.items` 内 / `$defs.T.additionalProperties` 内 / 两层嵌套 `$defs.T.items.properties.a.allOf` 均 `ApiError` 且 pointer 逐处点名；元素位内 `x-common.degraded` 被全深度标记扫描计入；`verify_degraded_marks` / `collect_nested_refs` 零改动 | `Backend.Core.Archi`（模块级：`api/schema_test.rs` 新 / 回归行） |
| AC-4 | **判定树与闸数**：判序固定（E → G1 → G4 → 适用性 → G2 值位根）；闸数仍九道；`VALUE_ONLY_KEYS` 及「条目层没有落点」专属文案零命中（源码自证）；`validate_schema` 签名零变化、写闸与装载期仍同一实现 | `Backend.Core.Archi`（模块级：`api/schema_test.rs` 改 + 新 + 源码自证行） |
| AC-5 | **Rust 产物**：`Tags` / `Labels` / `Modes` 三形态各出 newtype 元组结构体（`Vec<String>` / `BTreeMap<String, String>` / `Vec<Mode>`）；`derive` 与 wire 面与标量 newtype 同形（`Debug, Clone, PartialEq` + 条件 `Eq` + `Serialize, Deserialize, specta::Type`，零 `Copy` / `Hash` / `Default`）；`scalar_type` 零命中；map 条目不产 `impl Labels { pub fn new() … }`；`BTreeMap` import 自动补齐；`cargo check` 通过 | `Backend.Core.Archi`（模块级：`api/emit/rust_test.rs` 改 + 新 + 源码锚；`tests/golden_test.rs` 新 corpus emit case）；`cargo check` 属执行门禁（`## 不可测试项 5`） |
| AC-6 | **TS 产物**：`export type Tags = string[];` / `export type Labels = Record<string, string>;` / `export type Modes = Mode[];`；`tsc --noEmit` 通过 | `Backend.Core.Archi`（模块级：`api/emit/ts_test.rs` 新 + 回归；`tests/golden_test.rs` 新 corpus emit case）；`tsc --noEmit` 属执行门禁（`## 不可测试项 5`） |
| AC-7 | **分类与 DTO**：`def_shape` 八臂判序（`reexport → class → union → array / map → scalar → object`）；`categories` 八键（`array` / `map` 由容器条目计数，零值键可省）；`dto.rs` 文档列举改八形状；`bindings:export` 后 `bindings.ts` 仅 `ArchiInterfaceAsset` 文档注释行随动、类型形状与 `bindings.zod.ts` 零差异 | `Backend.Core.Archi`（模块级：`api/mod_test.rs` 改 + 新、`dto_test.rs` 改 + 新、`lib_test.rs` 回归锚；契约面 `ArchiInterfaceAsset` / `ArchiAssetSet` / `ArchiModuleDetail` / `ArchiModulePage` 条目行）；`Desktop.GeneratedBindings`（无测试变更 + 生成物 diff 属执行门禁，见 `## 不可测试项 3` / `5`） |
| AC-8 | **存量零回归与测试随动**：全仓 `*.schema.json` 与 `archi/tests/corpus/**` 过 `validate_schema`；`api:export` 后 `.i.rs` / `.i.ts` 零 diff（新例金样只新增，`DESKTOP_GOLDEN_REWRITE=1` 仅用于重写新增 case）；既有断言按 C5 随动（`schema_test` 条目层 `type` 值域反例拆「缺 `items` 拒 / 带 `items` 过」、判序用例翻转、允许集组合正例按形状族拆组、非类条目 `additionalProperties` 用例翻转；`mod_test` / `dto_test` 六形态 → 八形态；`rust_test` / `ts_test` 容器正例） | `Backend.Core.Archi`（模块级：`api/schema_test.rs` / `api/mod_test.rs` / `dto_test.rs` / `api/emit/rust_test.rs` / `api/emit/ts_test.rs` 随动行 + `tests/golden_test.rs` 既有语料回归行 + `lib_test.rs` 契约同源 / 契约面逐条在案回归锚 + 契约面 9 op / 157 具名类型回归行）；全仓 schema 扫描与 `api:export` 零 diff 属执行门禁（`## 不可测试项 5`） |
| AC-9 | **规格与版本纪律**：`openspec/specs/desktop-archi-api`、`desktop-archi-agent`、`desktop-ipc-type-bindings` 三处的 `categories` 六键表述随本 delta 归档为八键；`packages/desktop/package.json` `version` 按 patch +1（`tauri.conf.json` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动）；`archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors`，`artifacts` 三列保持全空；模型声明文件逐字不动 | 文件读数与静态 / `archi_check` 读数（`## 不可测试项 4` / `7`）；`Backend.Core.Archi` 章契约资产同源读盘行旁证（`Archi.schema.json` 零改动、`Archi.md` 改口在盘 C7） |

> **覆盖方式归处（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）**：
> - **AC-1 / AC-2 / AC-4** → `Backend.Core.Archi` 章 crate 内面 `validate_schema` / `verify_defs` / `verify_key_applicability` / `normalized_type` / `Layer` 行（容器正反例、适用性表两层同判、union 独占、值位数组形态归一、判序与闸数源码锚、专属文案退役）＋ 契约面 `ApiError` / `Contract` 条目行。
> - **AC-3** → `validate_schema` / `Layer` 跨模块组合行（R6 / R7 与嵌套 pointer）+ `verify_defs` 全深度扫描回归行。
> - **AC-5 / AC-6** → `rust::render` / `Shape` / `rust::scalar_type` 行 + `ts::render` 行 + `tests/golden_test.rs` 新 corpus emit case 双语言金样行 + 契约面 `EmitTarget` / `GeneratedFile` / `Position` 条目行。
> - **AC-7** → `def_shape` / `container_shape` 行 + 契约面 `ArchiInterfaceAsset` 条目行（含 dto 三段透传行：`types` 按 `$defs` 声明序 `["Tags", "Labels"]`、非字典序）+ `lib_test.rs` 契约资产同源行；`bindings.ts` 注释行与 `bindings.zod.ts` 零差异归执行门禁与无测试变更登记。
> - **AC-8** → 各测试文件既有断言随动行（含 design C5 未列的 `render良性对照仍产自动构造器` 翻面、`EMIT_CASES` 计数 4 → 5、`verify_defs值位type值域` / `verify_defs值位四个下行口` 夹具补 `type:"object"`）+ 契约面 9 op / 157 具名类型逐条回归行 + 存量语料零回归行 + 契约同源回归锚。
> - **AC-9** → `## 不可测试项 4`（版本 / 规格文本）、`## 不可测试项 7`（拓扑 / `archi_check` 读数）与契约资产同源读盘行（`Archi.md` C7 改口在盘）。

---

## 单元测试

### Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`api/schema.rs` / `api/mod.rs` / `dto.rs` / `api/emit/rust.rs` / `api/emit/ts.rs` / `lib.i.rs` 等均为模块内文件，**不另立文件级章节**（登记 `## 间接覆盖`）。本章标题即本批测试文件清单的唯一表达（7 份，全部既有：`lib_test.rs` 为入口同级契约面逐条在案断言 + 契约资产同源 / 键面零增删回归锚；`api/schema_test.rs` 改 + 新；`api/mod_test.rs` 改 + 新；`dto_test.rs` 改 + 新；`api/emit/rust_test.rs` 改 + 新 + 源码锚；`api/emit/ts_test.rs` 新 + 回归；`tests/golden_test.rs` 新 corpus emit case + `EMIT_CASES` 登记 + 存量语料回归）。契约面回归行所引用的其余既有测试文件（`resolve_test.rs` / `trace_test.rs` / `relation_test.rs` / `drift/*_test.rs` / `api/contract_test.rs` / `api/check_test.rs` / `api/extract/*_test.rs` / `edit/*_test.rs` / `scan/*_test.rs` / `graph_test.rs` / `model_test.rs` / `search_test.rs` / `tree_test.rs` / `tests/vocabulary_test.rs` 等）**零改动、原地复跑**，不在本章标题列内。

**测试面**：**有效契约**——`Archi.schema.json` 在盘、可解析且非空，与 `design.md` 两表一致性核对通过（见文首「一致性核对」）⇒ 测试面取 `archi_detail` 返回的接口面：**9 个 op + 157 个具名类型**（`$defs` 全量；`reexports = []` 零纯引用；`properties` 45 键 = 9 op + 36 类型导出 `$ref`，后者是纯引用、不另立条目）。逐个映射为 `#### 待测功能` 的 166 条条目（9 op + 157 具名类型），并在 `#### 用例` 至少各有一行覆盖；**用例条件**取 `design.md`（C1–C7、Q1–Q4、数据模型、变更清单、风险表）与 `desktop-archi-api` / `desktop-archi-agent` / `desktop-ipc-type-bindings` 三份 delta spec 的 `#### Scenario:`。`design.md`「crate 内面改动（非契约面）」的 7 函数 + 2 私有类型不属契约 op / 具名类型，**不入 `#### 待测功能`**；其行为用例在 `#### 用例` 中以 crate 内面标识符为测试对象给出（测试面不是它们，但它们是本变更实际改动的行为面，AC-1…AC-8 由其承载）。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/api/schema_test.rs`（改 + 新） | crate 内面 `validate_schema` / `verify_defs` / `verify_key_applicability` / `normalized_type` / `Layer` 全部行（条目层容器正反例、适用性表两层同判与 `type` 匹配、union 独占形状位、条目层值形状与 Q1 层界、值位 R6 / R7 与嵌套 pointer、边界值与超长 / 特殊字符、判序翻转与不遮蔽、闸数 / doc / 专属文案退役源码锚、`verify_mirror` / `Contract::from_schema` / 全深度扫描零改动回归）+ 既有夹具随动行（`verify_defs值位type值域` / `verify_defs值位四个下行口` 的 `$defs.T` 补 `type:"object"`） |
| `src/api/mod_test.rs`（改 + 新） | crate 内面 `container_shape` / `def_shape` 全部行（判据单点、`Some("array")` / `Some("map")` / `None`、八臂判序逐臂、可见性与 doc 八形态、既有形态逐值回归） |
| `src/dto_test.rs`（改 + 新） | 契约面 `ArchiInterfaceAsset` 行为行（八键分布同源、六形状夹具仍六键 / 缺省四路空表、`dto.rs` doc 八形状源码锚、`interface_asset` 逻辑零改动、`abstract` 六形态判读零改动）+ `ArchiAssetSet` / `ArchiModuleDetail` / `ArchiModulePage` 三段透传行（`types` 按 `$defs` 声明序 `["Tags", "Labels"]`，非字典序） |
| `src/api/emit/rust_test.rs`（改 + 新） | crate 内面 `rust::render` / `Shape` / `rust::scalar_type` 全部行（三形态容器 newtype、facet 同形、元素位嵌套、标量四值回归、自动构造器收紧与既有断言翻面、`needs_map_import`、`eq_able` 边界、`scalar_type` 退役与 `"i64"` 计数源码锚、`shape_of` 判序源码锚）+ 契约面 `Position` / `EmitTarget` / `GeneratedFile` / `GeneratedKind` / `Language` / `ModuleRef` 条目行 |
| `src/api/emit/ts_test.rs`（新 + 回归） | crate 内面 `ts::render` 全部行（三容器类型别名、元素位可空加括号与优先级、嵌套容器、非容器形态零随动、源码锚） |
| `tests/golden_test.rs`（新 + 回归） | 新 corpus emit case（三形态容器双语言金样）+ `EMIT_CASES` 登记（4 → 5）+ 存量 4 case / DSL / drift 语料零回归 + 语料目录镜像 |
| `src/lib_test.rs`（回归锚 + 新断言） | 契约面逐条在案行（9 op 名单 + 157 `$defs` 名单读盘断言、整份 `Archi.schema.json` 过 `validate_schema`）+ 契约资产同源行（`properties` 45 / `$defs` 157 零增删、`$defs.ArchiInterfaceAsset.description` 仍六形状（Q2）、`Archi.md` C7 改口在盘、`lib.i.rs` 零改动观察面）+ crate 根出口面零随动 + 契约面各域既有测试复跑锚 |

#### 待测功能

**操作（9，契约 `properties` 的 `x-function` 键，声明序）**

- `is_identifier()`: ASCII 标识符判据（`[A-Za-z_][A-Za-z0-9_]*`）——`properties` / `$defs` 键、操作名、参数名、`owner`、`$ref` 末段名共用这一条实现
- `is_fqn()`: 元素 FQN 形态判据——非空、不含路径分隔符与盘符前缀、无空段
- `resolve()`: 坐标切片——文件 / 目录 / 元素 FQN → 归属 · 区域四类 · 三资产在盘事实 · 缺口六类 · 资产落点 · 邻居汇总组；零解析零扫代码
- `edge_facts()`: 元素对的边事实——模型声明（可空）+ 代码实际用到的名字 + 两桶求差 + 命中点 + 取样面大小
- `trace_expand()`: 多跳邻域——起点 + 方向 + 1..3 跳 → 子图与收敛点（BFS 层序、同层 FQN 序、边端点序、`truncated` 留痕）
- `trace_path()`: 最短依赖链——找不到链回 `found = false`（缺席是事实），多解取一条确定性链
- `trace_subtree()`: 子树聚合——内部 / 入向 / 出向三类边与计数真值（层级容器影响面）
- `trace_edge()`: 元素对边事实的拓扑投影——与 `edge_facts` 同一份对账、以元素对为入口
- `load_config()`: 看护配置唯一读面——读 `<archi_dir>/config.json` 并校验（缺失即空配置、两级锚点二选一、`checks` 21 值封闭词表）

**具名类型（157，契约 `$defs` 全量，声明序；纯引用 0 条——`reexports = []`）**

- `ResolveInput`: 坐标查询入参（`files` / `dirs` / `elements` / `includeFiles`；三组坐标至少一组，全空由调用方与领域层各自拒）
- `ResolveReport`: 坐标切片根（`model` / `coverage` / `matches` / `elements` / `assetFiles` / `gaps` / `region` 键恒在场）
- `ResolveModel`: 模型规模事实（`elements` / `withPath` / `relations`）
- `ResolveCoverage`: 覆盖读数（`files` 输入真值 + 分类计数 + `truncated`）
- `ResolveMatch`: 单文件归属事实（`element = null` 即无主，无主是事实不是错误）
- `ResolveElement`: 单元素结构与资产事实（`entry` / `assets` / `gaps` / `neighbors` / `files`）
- `ResolveEntry`: 入口三态出线形态（`path` / `absence` / `problem` 三字段互斥）
- `ResolveAssets`: 三份资产在盘事实（`applicable` + `doc` / `schema` / `generated`）
- `ResolveAsset`: 单份资产派生路径与在盘事实（`path` / `present`）
- `ResolveAssetFiles`: 资产落点四类分组（`model` 可多条 + `doc` / `schema` / `generated`）
- `ResolveAssetFile`: 单条资产落点（`element` / `path` / `present`）
- `ResolveGaps`: 缺口六类事实数组（`unowned` / `paths` / `entries` / `docs` / `schemas` / `generated`）
- `ResolveNeighbors`: 邻居汇总组（整棵子树口径：`dependsOn` / `dependedBy` / `truncated`）
- `ResolveNeighbor`: 单对端全部贡献叶子边（`target` / `description`）
- `ResolveRegion`: 区域四类（`equal` / `inside` / `partial` / `containing` / `truncated`）
- `RegionEntry`: 区域内元素（`fqn` / `paths` 原文 / `children`）
- `RegionPartial`: 跨区域边界元素（`insidePaths` / `outsidePaths`）
- `ExpandRequest`: 多跳邻域入参（`element` / `direction` / `depth`）
- `PathRequest`: 最短依赖链入参（`from` / `to` / `direction`）
- `SubtreeRequest`: 子树聚合入参（`element`）
- `EdgeRequest`: 元素对边事实入参（`from` / `to`；未声明元素对同样可查）
- `TraceNode`: 拓扑节点（`fqn` / `kind` / `summary` / `path` / `distance`）
- `TopologyEdge`: 拓扑边（`from` / `to` / `description` / `apis` / `types`）
- `FrontierNode`: 收敛点（`fqn` / `out` / `in` 度数）
- `TraceCounts`: 计数位（`nodes` / `edges` / `frontier`；截断时仍是真值）
- `ExpandReport`: 多跳邻域报告（BFS 层序、同层 FQN 序、边端点序、`truncated`）
- `PathReport`: 最短链报告（`found = false` 缺席事实、确定一条链）
- `SubtreeEdges`: 子树三类边清单（`internal` / `incoming` / `outgoing`）
- `SubtreeCounts`: 子树三类边计数（不受清单上限影响）
- `SubtreeReport`: 子树聚合报告（`element` / `nodes` / `edges` / `counts` / `truncated`）
- `EdgeReport`: 元素对边事实报告（`declared` 可空 / 两桶求差 / `occurrences` / `scannedFiles`）
- `TraceOccurrence`: 命中点（`file` / `line` / `specifier` / `typeOnly`）
- `PairFacts`: 元素对事实面（声明 + 两桶求差 + 命中点 + 取样面大小）
- `PairDeclared`: 一条关系的模型声明面（`description` / `apis` / `types` / `modelFile` / `modelLine`）
- `TraceDirection`: 拓扑遍历方向封闭三值（`in` / `out` / `both`；`trace_path` 只收 `in`）
- `ArchiDriftKind`: 架构漂移判据词表封闭十值（camelCase；`apiWithoutPath` / `globImport` 末两位）
- `CheckConfig`: 看护配置两键封闭（`ignore` / `exclude`；文件缺失即空配置）
- `IgnoreRule`: 校验后的看护豁免（两级锚点二选一 + `checks` + `reason`）
- `ArchiDriftSuppressedEntry`: 被抑制违例条目五键（`kind` / `element` / `from` / `to` / `reason`）
- `Ancestor`: 一条继承边（`namespace` / `name`）
- `ApiCheckInput`: 判据求值入参（借用：`root` / `elements` / `relations` / `contracts` / `schemas` / `symbols` / `doc_present` / `facts`）
- `ApiError`: 接口面错误面封闭四值（`Io` / `Contract` / `Element` / `Syntax`）
- `ApiFindingSeverity`: 判据级档位封闭二值（`Warn` / `Error`；纯进程内）
- `ApiMeta`: 生成载元（`tool_version` / `common_digest` / `schema_uri` / `common`）
- `ApiParam`: 单参数（`name` / `ty` / `optional`）
- `ApiSnapshot`: 一次装载的只读快照（`contracts` / `schemas` / `symbols` / `doc_present`）
- `ApiStatus`: 接口承诺开关封闭二值（`declared` / `none`）
- `ApiSymbol`: 候选代码符号（`name` / `owner` / `kind` / `face` / `type_only` / `params` / `returns` / `is_async` / `line` / `file` / `visibility`）
- `ApiSymbolKind`: 代码符号形态封闭四值（`Type` / `Trait` / `Enum` / `Function`）
- `ApiType`: 归一逻辑类型（`Str` / `OwnedString` / `Int` / `Float` / `Bool` / `List` / `Map` / `Optional` / `Outcome` / `Named` / `Unknown`）
- `ArchiApiCheck`: 生成物新鲜度出线事实（`meta` / `mismatched` / `orphaned` / `missing`）
- `ArchiApiFinding`: 契约判据条目（`kind` / `category` / `element` / `target` / `message` / `occurrences` / `tier`）
- `ArchiApiFindingKind`: 接口判据种类封闭十一值（camelCase）
- `ArchiApiMeta`: 生成载元出线形态（`toolVersion` / `commonDigest`）
- `ArchiApiRef`: 接口状态与三条路径（`status` / `contractPath` / `schemaPath` / `generatedPath`）
- `ArchiApiWriteOutcome`: 生成物写盘结果（`written` / `unchanged`）
- `ArchiAssetSet`: 模块三份资产结构面（`topology` / `interface` / `doc`；三段各自 `present`）
- `ArchiChangeSummary`: 模型结构 diff 摘要（元素 / 关系增删计数 + `diagnostics`）
- `ArchiCheckStatus`: 检查结论状态封闭五值（`clean` / `errors` / `warnings` / `noChanges` / `skipped`）
- `ArchiDependedBy`: 入向汇总组（`source` / `description`）
- `ArchiDependsOn`: 出向汇总组（`target` / `description`）
- `ArchiDiagnostic`: 结构诊断投影（`kind` / `message` / `file` / `line` / `column`）
- `ArchiDiagnosticKind`: 结构诊断种类封闭十一值（camelCase）
- `ArchiDocAsset`: 文档资产段名与体量（`path` / `present` / `bytes` / `lines` / `headings`；零正文）
- `ArchiDriftEntry`: 漂移条目共用形状（`kind` / `from` / `to` / `message` / `occurrences`）
- `ArchiDriftModel`: 模型面事实（元素 / 关系计数 + `structuralErrors` / `warnings`）
- `ArchiDriftOccurrence`: 违例命中点（`file` / `line` / `specifier` / `typeOnly`）
- `ArchiDriftReport`: 架构漂移检查报告（`version` / `model` / `scan` / `errors` / `warnings` / `suppressed` / `apiFindings` / `status` 等）
- `ArchiElement`: 元素投影（`fqn` / `kind` / `path` / `summary` / `metadata` / `modelFile` / `modelLine` / `mark` / `api` / `entry` / `doc`）
- `ArchiElementBrief`: 元素薄条目（`fqn` / `kind` / `api` / `summary` / `hasPath`）
- `ArchiExcludedFile`: 被排除文件留痕（`file` / `rule`）
- `ArchiFileEntry`: 文件树条目七字段（`path` / `name` / `kind` / `mark` / `owners` / `contains` / `exists`）
- `ArchiFileTree`: 文件树数据（扁平 `entries`，`path` 字节序）
- `ArchiGraph`: 画布数据（`elements` / `relations` / `diagnostics`；停摆态恒空）
- `ArchiInterfaceAsset`: 接口资产键名摘要与形状分布（`ops` / `classes` / `types` / `reexports` / `categories` / `abstract` / `reexportedAs`；零 content）
- `ArchiReexportAlias`: 一跳再导出别名（`name` / `element` / `alias`）
- `ArchiMatchedElement`: 按元素聚合的归属结果（`element` / `files`）
- `ArchiModuleDetail`: 单元素详情（`element` / `dependsOn` / `dependedBy` / `children` / `doc` / `api` / `resolvedEntry` / `fileHash` / `assets` / `reading`）
- `ArchiModulePage`: `archi_module` 返回页（`detail` / `slice` / `rollup` 三段嵌套）
- `ArchiRollupGroup`: 汇总组（`target` / `description` / `apis` / `types` / `edges`）
- `ArchiRelation`: 关系投影（`from` / `to` / `description` / `mark` / `reason` / `apis` / `types`）
- `ArchiResolvedEntry`: 入口解析结果（`path` / `absence` / `problem` 三字段皆不省略）
- `ArchiScanReport`: 扫描面事实（`scannedFiles` / `excluded` / `unmatchedFiles` / `matched` / `unresolved`）
- `ArchiSearchResult`: 检索结果（`elements` 薄条目 + `doc` 路径串）
- `ArchiTopologyAsset`: 拓扑资产（`file` / `line` / `out` / `in` 汇总组数）
- `ArchiUnresolvedFile`: 不可判定文件留痕（`file` / `specifier` / `message`）
- `ArtifactDiff`: 三类差异（`mismatched` / `orphaned` / `missing`）
- `ArtifactWriter`: 生成物写盘端口（纯类型、无形状；实现由壳层注入）
- `BootstrapDrafts`: 起草两段文本（`schema` / `doc`；唯一返回形）
- `CheckError`: 判定域错误面封闭四值（`Stopped` / `Config` / `Scan` / `Syntax`）
- `CheckInput`: 判定入参（`root` / `change` / `cancel`）
- `CommonRule`: 跨语言映射规则一条（`rust` / `typescript` / `degraded` / `note`）
- `ConfigError`: 看护配置错误面二态（`Syntax` / `Invalid`）
- `Contract`: 一份接口定义的内存投影（`fqn` / `title` / `file` / `ops` / `classes` / `public_surface` / `public_classes` / `types` / `reexports` / `op_reexports`）
- `ContractOp`: 一个操作 + 其签名（`id` / `line` / `signature` / `reexport`）
- `DeleteSet`: 删除动作唯一入参形态（`elements` / `relations`）
- `DependencyEdge`: 跨元素依赖事实（`from` / `to` / `file` / `line` / `specifier` / `type_only` / `names` / `type_names` / `name_blind` / `reexport`）
- `Diagnostic`: 结构化诊断（`kind` / `message` / `file` / `line` / `column`）
- `EdgeMark`: 边标记封闭四值（`none` / `unfulfilled` / `crossKind` / `exempt`）
- `EditError`: 写面错误（`kind` + `facts`）
- `EditErrorKind`: 写面判据封闭二十三值（前置组二十一 + 自证组二）
- `EditWarning`: 一条写面 warning（`kind` / `severity` / `message`）
- `Element`: 单个架构元素（`fqn` / `kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` / `file` / `line`）
- `ElementFacts`: 一次判定所需元素级事实（纯类型、无形状；构建后只读）
- `ElementKind`: 元素种类封闭三值（`package` / `module` / `composite`）
- `ElementSpec`: 元素写回规格（`fqn` + 三态可写字段 + `relations` / `file` / `create` / `expect`）
- `EmitTarget`: 单份生成物渲染目标（`kind` / `form` / `is_public` / `modules`）
- `EntryAbsence`: 入口缺席两态（`undeclared` / `disabled`）
- `EntryForm`: 入口形态封闭三值（`Crate` / `SubdirModule` / `SingleFile`）
- `EntryProblem`: 入口不可用理由封闭二值（`Malformed` / `NotOnDisk`）
- `EntryState`: 入口解析结论封闭三态（`Resolved` / `Invalid` / `Absent`）
- `ExcludeSet`: 编译一次复用的排除矩阵（无形状；默认规则在前、配置追加在后）
- `ExportKind`: 导出面类别封闭三值（`Class` / `Function` / `Type`）
- `ExportSurface`: 单文件导出面（`symbols` / `named` / `star` / `declarations` / `imports` / `default_declaration`）
- `FileEntryKind`: 文件树条目形态封闭二值（`dir` / `file`）
- `FileTreeMark`: 文件树归属标记封闭四值（`elementRoot` / `member` / `containsElements` / `none`）
- `FixScope`: 处置对象封闭九值（纯进程内，零 serde / 零 specta）
- `FixTarget`: 处置落点层封闭二值（纯进程内 `Topology` / `Registry`）
- `GeneratedFile`: 应生成物内存载体（`path` / `content`；只承载「应生成什么」）
- `GeneratedKind`: 生成物种类封闭二值（`Rust` / `TypeScript`）
- `ImportBinding`: 一条顶层 import 绑定（`imported` / `namespace` / `specifier`；只供继承解析）
- `ImportFact`: 两套解析器的共同产出（`specifier` / `line` / `type_only` / `names` / `type_names` / `name_blind` / `reexport`）
- `Language`: 源文件语言封闭三值（`Rust` / `TypeScript` / `Unknown`）
- `Model`: 聚合后的完整模型（`elements` / `relations`）
- `ModelDiff`: 两模型结构差异（四类增删计数，全零即等价）
- `ModelGraph`: 内存架构图（无形状；唯一构建点产物、非 `Clone`）
- `ModelWrite`: 待落盘产物（`file` / `content` / `hash`）
- `ModuleRef`: 透传目标三项事实（`module_path` / `ts_specifier` / `is_public`）
- `NamedExport`: 一条具名 re-export（`local` / `exported` / `specifier` / `type_only`）
- `Neighborhood`: 1-hop 邻域三项（`depends_on` / `depended_by` / `children`）
- `NodeMark`: 节点标记封闭两值（`none` / `unfulfilled`）
- `OpReexport`: op reexport 目标（`target_fqn` / `op`）
- `Owner`: 归属结果封闭二值（`Element` / `None`）
- `OwnerIndex`: 归属索引（无形状；条目表 + 生成物入口索引）
- `ParseOutcome`: 解析产物（`model` + `diagnostics`）
- `Position`: 类型出现位置封闭三值（`Param` / `Return` / `Field`；位置词汇唯一落点）
- `Relation`: 单条关系（`from` / `to` / `description` / `apis` / `types` / `file` / `line` / `span`）
- `RelationSpec`: 内联出边唯一入参形态（`to` + 三态字段 + `action`）
- `RelationTally`: 内联出边四态计数（`created` / `updated` / `deleted` / `unchanged`）
- `Reorder`: 写回搬迁块回报（`moved` / `blocks` 恒在场）
- `RustError`: Rust 清单面错误二态（`Syntax` / `Invalid`）
- `RustResolver`: Rust specifier 解析器（无形状；crate 清单 + 模块路径 → 文件表）
- `ScanInput`: 扫描入参（`root` / `files` / `exclude` / `elements` / `cancel`）
- `ScanOutcome`: 扫描产出（`report` / `edges`）
- `SearchOutcome`: 检索结果（`element_fqns` / `doc`）
- `SearchScope`: 检索范围封闭三值（`elements` / `doc` / `all`）
- `SourceParser`: 单文件解析契约（无形状；关联函数无接收者）
- `SourceSpan`: 源文本字节区间（`start` / `end`；进程内、无 serde）
- `StarExport`: 一条通配 re-export（`specifier` / `type_only`）
- `SymbolFace`: 符号含义面封闭三值（`Type` / `Value` / `Both`）
- `TomlParser`: TOML 源解析器（无形状；`SourceParser` 唯一实现）
- `TsResolver`: TS / JS specifier 解析器（无形状；就近 tsconfig 缓存）
- `TypeDecl`: 顶层声明继承元数据（`name` / `line` / `is_interface` / `declares_constructor` / `ancestors` / `members` / `type_only`）
- `Visibility`: 可见性封闭四值（`External` / `CrateOnly` / `Unused` / `TestOnly`）
- `WriteAction`: 写面动作封闭二值（`Upsert` / `Delete`）
- `WriteCounts`: 元素 / 关系计数（`elements` / `relations`）
- `WriteOutcome`: 计划层产物（`write` / `warnings` / `changed` / `created` / `relations` / `counts` / `model` / `reordered`）

> 注：以上 166 条（9 op + 157 具名类型）即有效契约的接口面全量；`design.md`「crate 内面改动（非契约面）」的 `validate_schema` / `verify_defs` / `verify_key_applicability` / `normalized_type` / `container_shape` / `def_shape` / `rust::render` / `ts::render` / `rust::scalar_type`（删除）/ `Shape` / `Layer` **不是**契约 op / 具名类型，不列为本表条目；其行为条件在 `#### 用例` 中以该标识符为测试对象逐条给出（来源 `design.md` C1–C5 与三份 delta spec 的 `#### Scenario:`）。

#### 用例

> 表内前 9 行覆盖 9 个契约 op、次 157 行覆盖 157 个契约具名类型（与 `#### 待测功能` 逐条同名）；其后为 `design.md`「crate 内面改动（非契约面）」与契约资产同源的行为用例（测试对象为 crate 内面标识符）。全部用例的**用例条件**取自 `design.md` C1–C7 / Q1–Q4 / 数据模型 / 变更清单与三份 delta spec 的 `#### Scenario:`，不由接口定义复述替代。

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `is_identifier` | 回归 | `properties.is_identifier.x-function` 签名与描述零改动、`api:export` 后 `lib.i.rs` 零 diff；ASCII 标识符 `[A-Za-z_][A-Za-z0-9_]*` 既有越界用例复跑（`lib_test.rs::is_identifier形态越界`）；本变更新增判据在装载期复用此单点、不改判据 | 回归 |
| `is_fqn` | 回归 | 元素 FQN 形态判据 op 零改动；`lib_test.rs::is_fqn形态越界` 与 `api/paths_test.rs` 既有用例复跑（空段 / 路径分隔符 / 盘符前缀反例不许放行） | 回归 |
| `resolve` | 回归 | 坐标切片 op（`ResolveInput` → `ResolveReport`）零改动：`resolve_test.rs` 的归属 / 区域四类 / 资产落点 / 缺口六类 / 邻居汇总组既有用例复跑；「零解析零扫代码」纪律与契约描述零 diff | 回归 |
| `edge_facts` | 回归 | 元素对边事实 op（`EdgeRequest` → `EdgeReport`）零改动：`relation_test.rs` / `trace_test.rs` 既有声明可空 / 两桶求差 / 命中点用例复跑；未声明元素对可查 | 回归 |
| `trace_expand` | 回归 | 多跳邻域 op（`ExpandRequest` → `ExpandReport`）零改动：`trace_test.rs` BFS 层序 / 同层 FQN 序 / `truncated` 留痕用例复跑 | 回归 |
| `trace_path` | 回归 | 最短依赖链 op（`PathRequest` → `PathReport`）零改动：`trace_test.rs` 的 `found=false` 缺席事实 / 确定性链用例复跑 | 回归 |
| `trace_subtree` | 回归 | 子树聚合 op（`SubtreeRequest` → `SubtreeReport`）零改动：`trace_test.rs` 三类边清单与计数真值用例复跑 | 回归 |
| `trace_edge` | 回归 | 元素对边事实拓扑投影 op（`EdgeRequest` → `EdgeReport`）零改动：`trace_test.rs` 既有拓扑投影用例与 `edge_facts` 同源对账复跑 | 回归 |
| `load_config` | 回归 | 看护配置唯一读面 op（→ `CheckConfig`）零改动：`drift/config_test.rs` 的文件缺失空配置 / 两级锚点二选一 / `checks` 封闭词表用例复跑；`ConfigError` 二态不变 | 回归 |
| `ResolveInput` | 回归 | `resolve` 入参四键（`files`/`dirs`/`elements`/`includeFiles`）零改动（三组坐标至少给一组）；`resolve_test.rs` 既有正反例复跑；该 `$defs` 条目 `type:"object"` + `properties` + `required` 过新适用性表（`properties`/`required` ⇒ `object` 匹配）；`api:export` 后 `lib.i.rs` 零 diff | 回归 |
| `ResolveReport` | 回归 | 坐标切片根七段键恒在场（空输入各数组为空）；`resolve_test.rs` 既有切片断言复跑；契约条目零增量（`$defs` 157 零增删）且适用性表放行 | 回归 |
| `ResolveModel` | 回归 | 模型规模读数（`elements`/`withPath`/`relations`）；`resolve_test.rs` 既有模型规模断言复跑（空模型合法）；契约零增量 | 回归 |
| `ResolveCoverage` | 回归 | 覆盖读数 `files` 输入真值 + 分类计数 + 超上限截断只影响数组；`resolve_test.rs` 既有截断用例复跑 | 回归 |
| `ResolveMatch` | 回归 | 单文件归属 `element = null` 即无主；`resolve_test.rs` / `scan/owner_test.rs` 既有归属用例复跑（归属单源零改动） | 回归 |
| `ResolveElement` | 回归 | 单元素结构与资产事实（`entry`/`assets`/`gaps`/`neighbors`/`files`）；`resolve_test.rs` 既有用例复跑；三资产路径派生零改动 | 回归 |
| `ResolveEntry` | 回归 | 入口三态 `path`/`absence`/`problem` 互斥出线；`resolve_test.rs` 既有三态用例复跑；`entry_state` 单点零改动 | 回归 |
| `ResolveAssets` | 回归 | `applicable=false` 时三段恒「无路径、不在盘」；`resolve_test.rs` 既有用例复跑 | 回归 |
| `ResolveAsset` | 回归 | `path` 为 `null`（无落点）与 `present=false`（不在盘）两事可分；`resolve_test.rs` 既有用例复跑 | 回归 |
| `ResolveAssetFiles` | 回归 | 资产落点四类分组（`model` 可多条）；`resolve_test.rs` 既有用例复跑 | 回归 |
| `ResolveAssetFile` | 回归 | 单条资产落点（`element`/`path`/`present`）；`resolve_test.rs` 既有用例复跑 | 回归 |
| `ResolveGaps` | 回归 | 缺口六类事实数组（`unowned`/`paths`/`entries`/`docs`/`schemas`/`generated`，空数组即无缺口）；`resolve_test.rs` 既有用例复跑 | 回归 |
| `ResolveNeighbors` | 回归 | 邻居汇总组（整棵子树口径）；`resolve_test.rs` 与 `lib_test.rs` 既有汇总组断言复跑 | 回归 |
| `ResolveNeighbor` | 回归 | 单对端全部贡献叶子边（`target`/`description`）；`resolve_test.rs` 既有用例复跑 | 回归 |
| `ResolveRegion` | 回归 | 区域四类 `equal`/`inside`/`partial`/`containing`；`resolve_test.rs` 既有用例复跑 | 回归 |
| `RegionEntry` | 回归 | 区域内元素与命中 `paths` 原文；`resolve_test.rs` 既有用例复跑 | 回归 |
| `RegionPartial` | 回归 | 跨区域边界元素两份清单合计全部 `path` 条目；`resolve_test.rs` 既有用例复跑 | 回归 |
| `ExpandRequest` | 回归 | 多跳邻域入参（`element`/`direction`/`depth`）；`trace_test.rs` 既有正反例复跑；该条目过适用性表 | 回归 |
| `PathRequest` | 回归 | 最短链入参（`from`/`to`/`direction`）；`trace_test.rs` 既有用例复跑 | 回归 |
| `SubtreeRequest` | 回归 | 子树聚合入参（`element`）；`trace_test.rs` 既有用例复跑 | 回归 |
| `EdgeRequest` | 回归 | 元素对边事实入参（`from`/`to`，未声明元素对可查）；`trace_test.rs` / `relation_test.rs` 既有用例复跑 | 回归 |
| `TraceNode` | 回归 | 拓扑节点带 `kind`/`summary`/`path`/`distance`；`trace_test.rs` 既有用例复跑 | 回归 |
| `TopologyEdge` | 回归 | 拓扑边带 `apis`/`types` 两清单（与边事实两桶同源）；`trace_test.rs` 既有用例复跑 | 回归 |
| `FrontierNode` | 回归 | 收敛点 `fqn`/`out`/`in` 度数；`trace_test.rs` 既有用例复跑 | 回归 |
| `TraceCounts` | 回归 | 计数位 `nodes`/`edges`/`frontier` 与数组长度对拍（截断仍真值）；`trace_test.rs` 既有用例复跑 | 回归 |
| `ExpandReport` | 回归 | 多跳邻域报告（BFS 层序 / 同层 FQN 序 / 边端点序，同输入逐字节相同）；`trace_test.rs` 既有用例复跑 | 回归 |
| `PathReport` | 回归 | 最短链报告 `found=false` 缺席事实；`trace_test.rs` 既有用例复跑 | 回归 |
| `SubtreeEdges` | 回归 | 子树三类边清单（`internal`/`incoming`/`outgoing`）；`trace_test.rs` 既有用例复跑 | 回归 |
| `SubtreeCounts` | 回归 | 子树三类边计数真值（不受清单上限影响）；`trace_test.rs` 既有用例复跑 | 回归 |
| `SubtreeReport` | 回归 | 子树聚合报告（节点自身 + 全部后代，FQN 序）；`trace_test.rs` 既有用例复跑 | 回归 |
| `EdgeReport` | 回归 | 元素对边事实报告（`declared` 可空 / `scannedFiles = 0` 有效信号）；`trace_test.rs` / `relation_test.rs` 既有用例复跑 | 回归 |
| `TraceOccurrence` | 回归 | 命中点 `file`/`line`/`specifier`/`typeOnly`；`trace_test.rs` / `relation_test.rs` 既有用例复跑 | 回归 |
| `PairFacts` | 回归 | 元素对事实面；`trace_test.rs` 既有用例复跑（与 `edge_facts` 同一份对账） | 回归 |
| `PairDeclared` | 回归 | 模型声明面（说明 + 两清单 + 声明位置）；`trace_test.rs` 既有用例复跑 | 回归 |
| `TraceDirection` | 回归 | 封闭三值 `in`/`out`/`both`（`trace_path` 只收 `in`）；`trace_test.rs` 既有取值用例复跑；`oneOf` 全 `const` 无同层结构键 ⇒ union 独占形状位放行 | 回归 |
| `ArchiDriftKind` | 回归 | 封闭十值（camelCase）；`vocabulary_test.rs` / `drift/*_test.rs` 既有词表对拍复跑；契约零增量 | 回归 |
| `CheckConfig` | 回归 | 两键封闭（`ignore`/`exclude`），缺失即空配置；`drift/config_test.rs` 既有 `load_config` 用例复跑 | 回归 |
| `IgnoreRule` | 回归 | 两级锚点二选一 + `checks` + `reason`；`drift/config_test.rs` 既有正反例复跑 | 回归 |
| `ArchiDriftSuppressedEntry` | 回归 | 五键锚点与检查项；`drift/report_test.rs` 既有抑制条目用例复跑 | 回归 |
| `Ancestor` | 回归 | 继承边 `namespace`/`name`；`api/extract/*_test.rs` 既有祖先解析用例复跑 | 回归 |
| `ApiCheckInput` | 回归 | 判据求值入参八字段（借用零 clone）；`api/check_test.rs` 既有用例复跑；本变更新增适用性表不改变 api 判据输入装配 | 回归 |
| `ApiError` | 异常 | 封闭四值；容器 / 适用性违例归 `ApiError::Contract`（文案点名 pointer + 族别「结构键适用性」+ 一条可执行出路、写闸零落盘），语法错仍归 `ApiError::Syntax`；`api/schema_test.rs` / `api/contract_test.rs` 既有变体断言复跑 | 修改 |
| `ApiFindingSeverity` | 回归 | 封闭二值（纯进程内）；`api/check_test.rs` 既有档位用例复跑 | 回归 |
| `ApiMeta` | 回归 | 生成载元四字段（`tool_version`/`common_digest`/`schema_uri`/`common`）；`api/schema_test.rs` / `api/contract_test.rs` 既有构造复跑；`common.json` 零改动 | 回归 |
| `ApiParam` | 回归 | 单参数 `name`/`ty`/`optional`；`api/emit/mod_test.rs` 既有签名比对用例复跑（参数名不参与比对） | 回归 |
| `ApiSnapshot` | 回归 | 装载快照四字段；`api/mod_test.rs` 既有用例复跑 | 回归 |
| `ApiStatus` | 回归 | 封闭二值 `declared`/`none`（缺省 `Declared`）；`dto_test.rs` / `api/paths_test.rs` 既有用例复跑 | 回归 |
| `ApiSymbol` | 回归 | 候选代码符号字段面；`api/extract/*_test.rs` 既有抽取用例复跑；抽取面与本变更零交集 | 回归 |
| `ApiSymbolKind` | 回归 | 封闭四值；`api/extract/*_test.rs` 既有取值用例复跑 | 回归 |
| `ApiType` | 回归 | 归一逻辑类型十一值；`api/check_test.rs` / `api/extract/*_test.rs` 既有归一用例复跑；`Position` 归一零改动 | 回归 |
| `ArchiApiCheck` | 回归 | 三类差异出线事实；`dto_test.rs` / `lib_test.rs` 既有用例复跑；本批契约零增量 ⇒ `api:export` 后零 diff | 回归 |
| `ArchiApiFinding` | 回归 | 判据条目七字段；`api/check_test.rs` 既有用例复跑；`apiFindings` 装配零改动 | 回归 |
| `ArchiApiFindingKind` | 回归 | 封闭十一值（camelCase）；`vocabulary_test.rs` / `api/check_test.rs` 既有词表与取值用例复跑；`apiRefMissing` 描述句契约同源断言（`lib_test.rs`）不受影响 | 回归 |
| `ArchiApiMeta` | 回归 | 出线形态两字段 `toolVersion`/`commonDigest`；`dto_test.rs` 既有用例复跑 | 回归 |
| `ArchiApiRef` | 回归 | 状态 + 三路径四字段（各自按在盘事实出线）；`dto_test.rs` 既有用例复跑 | 回归 |
| `ArchiApiWriteOutcome` | 回归 | `written`/`unchanged`；`dto_test.rs` / `api/mod_test.rs` 既有用例复跑 | 回归 |
| `ArchiAssetSet` | 回归 | 三份资产结构面三段各自 `present`；`api/emit/rust_test.rs` / `dto_test.rs` 既有夹具复跑；`interface` 段经 `dto::interface_asset` 单点透传（`categories` 八键随 `ArchiInterfaceAsset` 行） | 回归 |
| `ArchiChangeSummary` | 回归 | 元素 / 关系增删计数 + 诊断；`dto_test.rs` / `diff_test.rs` 既有用例复跑 | 回归 |
| `ArchiCheckStatus` | 回归 | 封闭五值（`noChanges` 驼峰）；`drift/report_test.rs` / `vocabulary_test.rs` 既有词表复跑 | 回归 |
| `ArchiDependedBy` | 回归 | `source`/`description`；`api/schema_test.rs` 既有夹具复跑 | 回归 |
| `ArchiDependsOn` | 回归 | `target`/`description`；`api/check_test.rs` / `api/schema_test.rs` 既有夹具复跑 | 回归 |
| `ArchiDiagnostic` | 回归 | 诊断投影五字段（`line==0` 位置未知）；`dto_test.rs` / `drift/report_test.rs` 既有用例复跑 | 回归 |
| `ArchiDiagnosticKind` | 回归 | 封闭十一值（camelCase）；`vocabulary_test.rs` 既有词表对拍复跑；零改动 | 回归 |
| `ArchiDocAsset` | 回归 | 文档段名与体量四字段（零正文）；`api/emit/rust_test.rs` / `dto_test.rs` 既有用例复跑 | 回归 |
| `ArchiDriftEntry` | 回归 | 五字段漂移条目共用形状；`drift/report_test.rs` / `tests/golden_test.rs` 既有用例复跑 | 回归 |
| `ArchiDriftModel` | 回归 | 模型面事实四字段；`drift/report_test.rs` 既有用例复跑 | 回归 |
| `ArchiDriftOccurrence` | 回归 | 命中点四字段；`drift/report_test.rs` / `relation_test.rs` 既有用例复跑 | 回归 |
| `ArchiDriftReport` | 回归 | 报告字段面（`version` / `status` / `suppressed` / `apiFindings` 等）；`drift/report_test.rs` / `tests/golden_test.rs` 既有语料复跑；本变更零判据改动 ⇒ `archi_check` 不新增错 | 回归 |
| `ArchiElement` | 回归 | 元素投影十一字段（`modelFile`/`modelLine` 可 `edit`）；`dto_test.rs` / `api/paths_test.rs` 既有用例复跑 | 回归 |
| `ArchiElementBrief` | 回归 | 薄条目五字段；`dto_test.rs` 既有用例复跑 | 回归 |
| `ArchiExcludedFile` | 回归 | 排除留痕 `file`/`rule`；`drift/report_test.rs` 既有用例复跑 | 回归 |
| `ArchiFileEntry` | 回归 | 七字段按声明序出线；`tree_test.rs` / `dto_test.rs` 既有用例复跑 | 回归 |
| `ArchiFileTree` | 回归 | 扁平 `entries`、`path` 字节序；`tree_test.rs` 既有用例复跑 | 回归 |
| `ArchiGraph` | 回归 | `elements`/`relations`/`diagnostics`（停摆态恒空）；`graph_test.rs` / `dto_test.rs` 既有用例复跑 | 回归 |
| `ArchiInterfaceAsset` | 正向 | `categories` 八键同源（`def_shape` 单点）：`$defs` 夹具增 array / map 两条 ⇒ 八键各 1（`array`/`class`/`enum`/`map`/`object`/`reexport`/`scalar`/`variant`，BTreeMap 字典序）、`types` 计数 5 → 7；`reexportedAs` 列不变；契约条目形状零变化（`categories` 仍 `Record<string, number>`） | 修改 |
| `ArchiReexportAlias` | 回归 | 三字段 `name`/`element`/`alias` 皆 required；`lib_test.rs` 契约同源断言与 `dto_test.rs` 既有用例复跑 | 回归 |
| `ArchiMatchedElement` | 回归 | `element`/`files`；`drift/report_test.rs` 既有用例复跑 | 回归 |
| `ArchiModuleDetail` | 回归 | 详情十字段（`assets.interface.categories` 随 `dto` 单点八键）；`dto_test.rs` / `vocabulary_test.rs` 既有用例复跑；`archi_detail` 响应形状零变化 | 回归 |
| `ArchiModulePage` | 回归 | `detail`/`slice`/`rollup` 三段嵌套；`dto_test.rs` / `lib_test.rs` 既有用例复跑 | 回归 |
| `ArchiAssetSet` / `ArchiModuleDetail` / `ArchiModulePage` | 正向 | dto 三段透传同源（`dto_test.rs` · 容器条目经资产集与详情页三段透传）：同一 `$defs` 夹具含容器条目，`Tags` 先于 `Labels` 声明 ⇒ `detail.assets.interface.types` 按 `$defs` **声明序**为 `["Tags", "Labels"]`（MUST NOT 按字典序写成 `["Labels", "Tags"]`）；容器条目无 `$ref` ⇒ 非透传条目、落 `types` 列；`page.detail.assets` 与 `module_detail(...).assets` 逐字相等；`assets.interface` 经 `dto::interface_asset` 单点产出，`categories` 的 `array` / `map` 各 1 且线格式 `detail.assets.interface.categories.array == 1` | 新增 |
| `ArchiRollupGroup` | 回归 | `target`/`description`/`apis`/`types`/`edges`；`dto_test.rs` / `lib_test.rs` 既有用例复跑 | 回归 |
| `ArchiRelation` | 回归 | 关系投影七字段（`reason` 恒 `null`）；`relation_test.rs` / `dto_test.rs` 既有用例复跑 | 回归 |
| `ArchiResolvedEntry` | 回归 | 三字段皆不省略（`absence` 两态）；`dto_test.rs` 既有用例复跑 | 回归 |
| `ArchiScanReport` | 回归 | 五字段扫描事实；`scan/mod_test.rs` / `drift/report_test.rs` 既有用例复跑 | 回归 |
| `ArchiSearchResult` | 回归 | `elements` + `doc`；`dto_test.rs` / `search_test.rs` 既有用例复跑 | 回归 |
| `ArchiTopologyAsset` | 回归 | `file`/`line`/`out`/`in`；`api/emit/rust_test.rs` 既有夹具复跑；零改动 | 回归 |
| `ArchiUnresolvedFile` | 回归 | 三字段留痕；`drift/report_test.rs` / `api/check_test.rs` 既有用例复跑 | 回归 |
| `ArtifactDiff` | 回归 | 三类差异三列；`api/diff_test.rs` 既有用例复跑 | 回归 |
| `ArtifactWriter` | 回归 | 无形状纯类型端口（契约词汇表达不了，仅占导出名）；`api/mod_test.rs` 既有用例复跑；`type` 缺省且无结构键 ⇒ 适用性表不约束 | 回归 |
| `BootstrapDrafts` | 回归 | `schema`/`doc` 两段文本；`api/mod_test.rs` 既有用例复跑；起草零写盘 | 回归 |
| `CheckError` | 回归 | 封闭四值（`Stopped`/`Config`/`Scan`/`Syntax`）；`drift/*_test.rs` 既有用例复跑；`ApiError::Syntax` 映射 `CheckError::Syntax` 不变 | 回归 |
| `CheckInput` | 回归 | `root`/`change`/`cancel`；`drift/mod_test.rs` 既有用例复跑 | 回归 |
| `CommonRule` | 回归 | `rust`/`typescript`/`degraded`/`note`；`api/emit/rust_test.rs` / `api/emit/ts_test.rs` 既有用例复跑；`common.json` 零改动 | 回归 |
| `ConfigError` | 回归 | 封闭二态 `Syntax`/`Invalid`；`drift/config_test.rs` 既有用例复跑 | 回归 |
| `Contract` | 正向 | `Contract::from_schema` 按 `is_reexport_entry` 二分——容器条目无 `$ref` 自动落 `types` 面（`Tags` / `Labels` / `Modes` 出现于 `types`）；`reexports` / `op_reexports` 零变化；字段集十键零改动；`api/contract_test.rs` 既有用例复跑 | 修改 |
| `ContractOp` | 回归 | `signature` 解包 `x-function` 并丢弃 `description`；容器条目不产 op；`reexport` 恒 `Option<OpReexport>`；`api/contract_test.rs` / `lib_test.rs` 既有用例复跑 | 回归 |
| `DeleteSet` | 回归 | `elements`/`relations`；`edit/mod_test.rs` 既有用例复跑 | 回归 |
| `DependencyEdge` | 回归 | 十字段依赖事实；`scan/mod_test.rs` / `drift/fact_test.rs` 既有用例复跑 | 回归 |
| `Diagnostic` | 回归 | `kind`/`message`/`file`/`line`/`column`；`model_test.rs` / `parse/*_test.rs` 既有用例复跑 | 回归 |
| `EdgeMark` | 回归 | 封闭四值；`vocabulary_test.rs` / `dto_test.rs` 既有用例复跑 | 回归 |
| `EditError` | 回归 | `kind` + `facts`；`edit/mod_test.rs` 既有用例复跑 | 回归 |
| `EditErrorKind` | 回归 | 封闭二十三值；`edit/mod_test.rs` / `lib_test.rs` 既有用例复跑；`TargetInvalid` 描述句契约同源断言（`lib_test.rs`）不变 | 回归 |
| `EditWarning` | 回归 | `kind`/`severity`/`message`；`edit/warnings_test.rs` 既有用例复跑 | 回归 |
| `Element` | 回归 | 元素模型十字段；`model_test.rs` / `graph_test.rs` 既有用例复跑 | 回归 |
| `ElementFacts` | 回归 | 无形状纯类型（判定用只读事实）；`api/check_test.rs` / `drift/fact_test.rs` 既有用例复跑 | 回归 |
| `ElementKind` | 回归 | 封闭三值（`domain` 已离场）；`vocabulary_test.rs` / `dto_test.rs` 既有词表复跑 | 回归 |
| `ElementSpec` | 回归 | 写回规格十二字段（`create` 描述句契约同源）；`edit/*_test.rs` / `lib_test.rs` 既有用例复跑 | 回归 |
| `EmitTarget` | 回归 | 四字段渲染目标；`render` 签名与入参零改动；`api/emit/rust_test.rs` / `api/emit/ts_test.rs` 既有夹具复跑；容器渲染由 `container_shape` 分支承接、不增 `EmitTarget` 字段 | 回归 |
| `EntryAbsence` | 回归 | 封闭二值 `undeclared`/`disabled`；`dto_test.rs` / `api/paths_test.rs` 既有用例复跑 | 回归 |
| `EntryForm` | 回归 | 封闭三值；`api/paths_test.rs` 既有用例复跑 | 回归 |
| `EntryProblem` | 回归 | 封闭二值；`api/paths_test.rs` / `dto_test.rs` 既有用例复跑 | 回归 |
| `EntryState` | 回归 | 封闭三态；`api/paths_test.rs` 既有用例复跑 | 回归 |
| `ExcludeSet` | 回归 | 无形状纯类型（排除矩阵）；`scan/exclude_test.rs` / `tree_test.rs` 既有用例复跑 | 回归 |
| `ExportKind` | 回归 | 封闭三值；`api/extract/ts_test.rs` / `api/contract_test.rs` 既有用例复跑 | 回归 |
| `ExportSurface` | 回归 | 六字段导出面；`api/extract/ts_test.rs` 既有用例复跑 | 回归 |
| `FileEntryKind` | 回归 | 封闭二值；`tree_test.rs` / `dto_test.rs` 既有用例复跑 | 回归 |
| `FileTreeMark` | 回归 | 封闭四值；`tree_test.rs` / `vocabulary_test.rs` 既有用例复跑 | 回归 |
| `FixScope` | 回归 | 封闭九值（纯进程内）；`drift/report_test.rs` / `lib_test.rs` 既有用例复跑 | 回归 |
| `FixTarget` | 回归 | 封闭二值（纯进程内）；`drift/report_test.rs` 既有用例复跑 | 回归 |
| `GeneratedFile` | 正向 | `path` + `content` 两字段；容器产物以 `.i.rs` / `.i.ts` 文本落于 `content`（`pub struct Tags(pub Vec<String>);` / `export type Tags = string[];`）；`api/mod_test.rs` 既有用例复跑 | 修改 |
| `GeneratedKind` | 回归 | 封闭二值 `Rust`/`TypeScript`；`api/paths_test.rs` / `api/render_test.rs` 既有用例复跑 | 回归 |
| `ImportBinding` | 回归 | `imported`/`namespace`/`specifier`；`api/extract/ts_test.rs` 既有用例复跑 | 回归 |
| `ImportFact` | 回归 | 七字段 import 事实；`scan/ts_test.rs` / `drift/fact_test.rs` 既有用例复跑 | 回归 |
| `Language` | 回归 | 封闭三值；`dto_test.rs` / `api/paths_test.rs` 既有用例复跑 | 回归 |
| `Model` | 回归 | `elements`/`relations`；`model_test.rs` / `graph_test.rs` 既有用例复跑 | 回归 |
| `ModelDiff` | 回归 | 四类增删计数；`diff_test.rs` 既有用例复跑 | 回归 |
| `ModelGraph` | 回归 | 无形状纯类型（唯一构建点产物）；`graph_test.rs` / `search_test.rs` 既有用例复跑 | 回归 |
| `ModelWrite` | 回归 | `file`/`content`/`hash`；`edit/mod_test.rs` 既有用例复跑 | 回归 |
| `ModuleRef` | 回归 | `module_path`/`ts_specifier`/`is_public`；`api/emit/rust_test.rs` / `api/emit/ts_test.rs` 既有透传夹具复跑 | 回归 |
| `NamedExport` | 回归 | `local`/`exported`/`specifier`/`type_only`；`api/extract/ts_test.rs` 既有用例复跑 | 回归 |
| `Neighborhood` | 回归 | 三项 1-hop 邻域；`graph_test.rs` 既有用例复跑 | 回归 |
| `NodeMark` | 回归 | 封闭两值；`dto_test.rs` / `api/check_test.rs` 既有用例复跑 | 回归 |
| `OpReexport` | 回归 | `target_fqn`/`op` 两字段皆 required；`lib_test.rs` 契约同源断言与 `api/contract_test.rs` 既有用例复跑 | 回归 |
| `Owner` | 回归 | 封闭二值 `Element`/`None`；`tree_test.rs` / `scan/owner_test.rs` 既有用例复跑 | 回归 |
| `OwnerIndex` | 回归 | 无形状纯类型（归属索引）；`tree_test.rs` / `drift/fact_test.rs` 既有用例复跑 | 回归 |
| `ParseOutcome` | 回归 | `model` + `diagnostics`；`parse/*_test.rs` / `model_test.rs` 既有用例复跑 | 回归 |
| `Position` | 修改 | `Param`/`Return`/`Field` 三值；本变更 `rust::type_block` 的 `Shape::Newtype` 臂改经 `value_type(definition, Position::Field, view.common)`——`Position::Field` 对容器值位出 `Vec<T>` / `BTreeMap<String, T>`、对标量四值逐字不变（`String` / `i64` / `f64` / `bool`）；`Position` 枚举本身零改动 | 修改 |
| `Relation` | 回归 | `from`/`to`/`description`/`apis`/`types`/`file`/`line`/`span`；`model_test.rs` / `relation_test.rs` 既有用例复跑 | 回归 |
| `RelationSpec` | 回归 | `to` + 三态字段 + `action`；`edit/mod_test.rs` 既有用例复跑 | 回归 |
| `RelationTally` | 回归 | 四态计数；`edit/mod_test.rs` 既有用例复跑 | 回归 |
| `Reorder` | 回归 | `moved`/`blocks` 恒在场；`edit/mod_test.rs` 既有用例复跑 | 回归 |
| `RustError` | 回归 | 封闭二态 `Syntax`/`Invalid`；`scan/rust_test.rs` 既有用例复跑 | 回归 |
| `RustResolver` | 回归 | 无形状纯类型（Rust specifier 解析）；`scan/rust_test.rs` 既有用例复跑 | 回归 |
| `ScanInput` | 回归 | `root`/`files`/`exclude`/`elements`/`cancel`；`scan/mod_test.rs` 既有用例复跑 | 回归 |
| `ScanOutcome` | 回归 | `report`/`edges`；`scan/mod_test.rs` 既有用例复跑 | 回归 |
| `SearchOutcome` | 回归 | `element_fqns`/`doc`；`search_test.rs` 既有用例复跑 | 回归 |
| `SearchScope` | 回归 | 封闭三值；`search_test.rs` / `vocabulary_test.rs` 既有用例复跑 | 回归 |
| `SourceParser` | 回归 | 无形状纯类型（单文件解析契约）；`parse/toml_test.rs` / `model_test.rs` 既有用例复跑 | 回归 |
| `SourceSpan` | 回归 | `start`/`end`（进程内无 serde）；`model_test.rs` 既有用例复跑 | 回归 |
| `StarExport` | 回归 | `specifier`/`type_only`；`api/extract/ts_test.rs` 既有用例复跑 | 回归 |
| `SymbolFace` | 回归 | 封闭三值 `Type`/`Value`/`Both`；`api/extract/*_test.rs` / `api/check_test.rs` 既有用例复跑 | 回归 |
| `TomlParser` | 回归 | 无形状纯类型（`SourceParser` 唯一实现）；`parse/toml_test.rs` 既有用例复跑 | 回归 |
| `TsResolver` | 回归 | 无形状纯类型（TS/JS specifier 解析）；`scan/ts_test.rs` / `api/extract/ts_test.rs` 既有用例复跑 | 回归 |
| `TypeDecl` | 回归 | 七字段继承元数据；`api/extract/rust_test.rs` / `api/extract/ts_test.rs` 既有用例复跑 | 回归 |
| `Visibility` | 回归 | 封闭四值；`api/extract/*_test.rs` / `api/check_test.rs` 既有用例复跑 | 回归 |
| `WriteAction` | 回归 | 封闭二值 `Upsert`/`Delete`；`edit/mod_test.rs` / `lib_test.rs` 既有用例复跑 | 回归 |
| `WriteCounts` | 回归 | `elements`/`relations`；`edit/mod_test.rs` 既有用例复跑 | 回归 |
| `WriteOutcome` | 回归 | 八字段计划层产物（`warnings` 恒在场）；`edit/mod_test.rs` / `dto_test.rs` 既有用例复跑 | 回归 |
| `validate_schema` | 正向 | 条目层具名容器过写闸与装载校验：`{"$defs":{"T":{"type":"array","items":{"type":"string"}}}}` 与 `{"$defs":{"T":{"type":"object","additionalProperties":{"type":"string"}}}}`，在 `properties` 写同名镜像 `$ref` ⇒ `validate_schema(FQN, text)` 返回 `Ok`（`verify_mirror` 零改动放行）；容器条目无 `$ref` ⇒ `Contract::from_schema` 按 `is_reexport_entry` 二分自动落 `types` 面（零新语法、零新 `x-` 键、零新落点） | 新增 |
| `validate_schema` | 正向 | 三形态容器 `Tags`（`type:"array"` + `items:{"type":"string"}`）/ `Labels`（`type:"object"` + `additionalProperties:{"type":"string"}`）/ `Modes`（`type:"array"` + `items:{"$ref":"#/$defs/Mode"}`，`Mode` 为既有封闭枚举）各写同名镜像 `properties.<k>: {"$ref":"#/$defs/<k>"}` 后整份 schema 过 `validate_schema`；`Contract.types` 数组含三者 | 新增 |
| `validate_schema` | 异常 | 条目层容器违例逐项 `ApiError` 且写闸零落盘（新建文件不产生、既有文件逐字节不变）：`{"type":"array"}` 缺 `items`；`{"items":{"type":"string"}}` 缺 `type`；`{"type":"object","additionalProperties":false}`（布尔 `false`）；`additionalProperties: true`；`additionalProperties` 为数组 / `null`；条目层 `properties` ∧ `additionalProperties` 并存；`{"type":"array","properties":{"a":{"type":"string"}}}`；`{"type":"object","items":{"type":"string"}}`——文案各点名 pointer + 族别「结构键适用性」+ 一条可执行出路。**另列闭合闸例（MUST NOT 归入适用性族）**：条目层 `{"type":"array","required":["a"]}`（无 `properties`）由既有 `required ⊆ properties` 闭合闸先拒——文案点名 `$defs.T.required[0]`、「`required` 与 `properties` 必须闭合」出路，不含族别「结构键适用性」（不重复判、先于 `verify_defs`） | 新增 |
| `validate_schema` | 异常 | 条目层 `type:"null"` 与数组形态 `["object","null"]` / `["string"]` 仍 `ApiError`（nullable 只属值位）；文案点名 `$defs.<T>.type`、并列六值值域（`object / string / integer / number / boolean / array`）并给改口出路（`items`（`type:"array"`，必填）/ 对象型 `additionalProperties`（`type:"object"`）；可空仍只写值位） | 修改 |
| `validate_schema` | 异常 | `x-class` 与容器结构互斥：`{"type":"object","x-class":true,"additionalProperties":{"type":"string"}}` 命中「与「类」语义互斥」族（出路改口为「去掉 `x-class` 变具名 map 类型（`type:"object"` + 对象型 `additionalProperties` ⇒ newtype `BTreeMap<String, T>`）」，删「不渲染」措辞）；`{"type":"array","x-class":true,"items":{"type":"string"}}` 命中 `x-class` 骨架「必须是 object」文案；两者均不落适用性表族、不抵达渲染期 | 修改 |
| `validate_schema` | 边界 | 字符串与非字符串边界：条目层 `type` 取 `""`（空串）、1200 字符超长串、`"Object"`（大小写）、`"object "`（尾空格）、含 `\n` / `\0` / emoji 的串、数字 `1`、`null` ⇒ 逐形态 `Err` 且零 panic、点名 `$defs.<T>.type`；合法容器条目的 `description` / `$comment` 含超长串与 emoji 不误伤；`$defs` 含 100 个容器条目（每类带同名镜像）⇒ `Ok` 且零 panic | 新增 |
| `validate_schema` | 回归 | 写闸与装载期同一实现：同一份坏 schema 经 `validate_schema` 与 `verify_defs` 的错误文案逐字相等；`validate_schema` 签名不变（`pub fn validate_schema(fqn: &str, text: &str) -> Result<Contract, ApiError>`）；体内闸调用序 ①–⑧ + `Contract::from_schema` + `contract::verify` + `verify_defs`（九道闸，零第十道） | 回归 |
| `verify_defs` | 正向 | 条目层允许集组合正例按形状族拆组（MUST NOT 再全塞一条目）：对象族 `type:"object"` + `properties` + `required`；数组族 `type:"array"` + `items`；map 族 `type:"object"` + 对象型 `additionalProperties`；封闭词表族 `oneOf` 全 `const` + `default`；类族 `x-class` + `x-constructor` + `x-static`；标量族 `type:"string"` + 数值界四键；注记叠加（`description` / `$comment` / `title` / `examples` / `x-common`）——各组独立 `Ok` | 修改 |
| `verify_defs` | 异常 | 适用性表 `type` 匹配两层同判：`items` 存在 ⇒ 归一 `type` 必须 == `"array"`；`additionalProperties` / `properties` / `required` 存在 ⇒ 归一 `type` 必须 == `"object"`；`type` 缺省或错配即拒（条目层 `{"type":"string","properties":{"a":{"type":"string"}}}`、`{"type":"object","items":{"type":"string"}}`；值位 `{"type":"string","properties":{"a":{"type":"string"}}}`、`{"type":"array","required":["a"]}`——`required` 错配的适用性族例走值位，pointer 点名 `.required`）；**条目层 `{"type":"array","required":["a"]}`（无 `properties`）由既有 `required ⊆ properties` 闭合闸先拒**（pointer `$defs.T.required[0]`、闭合闸文案，不落适用性族、不重复判）；文案点名 `.type` 与成员键、族别「结构键适用性」+ 一条可执行出路 | 新增 |
| `verify_defs` | 异常 | union 独占形状位两层同判：`oneOf` 或 `anyOf` 同层并存 `type` / `properties` / `required` / `items` / `additionalProperties` 任一项 ⇒ 拒（条目层 `{"oneOf":[{"const":"a"}],"type":"object"}`；值位 `{"anyOf":[{"type":"string"},{"type":"null"}],"items":{"type":"string"}}`；值位 `{"oneOf":[{"const":"a"}],"properties":{}}` 等）；文案点名 union 与并存兄弟键、出路「只留一个形状」；`oneOf` ∧ `anyOf` 互斥仍由 G4 先判（两层同判） | 新增 |
| `verify_defs` | 正向 | union 独占合法对照：条目层 `{"oneOf":[{"const":"a"},{"const":"b"}],"default":"a"}`、值位 `{"oneOf":[{"const":"a"}],"description":"…"}` 与值位可空联合 `{"anyOf":[X,{"type":"null"}]}`（无兄弟结构键）均 `Ok`；`description` / `$comment` / `title` / `examples` / `x-common` 可与 union 并存 | 新增 |
| `verify_defs` | 正向 | 值位数组形态按非 `null` 项归一：既有 18 处形态 `{"type":["array","null"],"items":{"type":"string"}}` 在条目成员位 / 参数位 / `returns` 位不误伤（`items` ⇒ 归一 `array`）；`{"type":["object","null"],"additionalProperties":{"type":"string"}}` 同样 `Ok`；`["string","null"]` 无结构键不受适用性表影响；`["array","null"]` 配 `properties` 仍拒（归一 `array` 与 `properties` 错配） | 新增 |
| `verify_defs` | 异常 | 条目层附加值形状（`Layer::Entry`）：`type:"array"` 的 `items` 值须 JSON 对象——数组形态 `[{…}]` / 布尔 `false` / `null` / 字符串拒；`additionalProperties` 值须 JSON 对象——布尔 `false` / `true` / 数组 / `null` / 字符串拒；`properties` ∧ `additionalProperties` 并存拒（fail-closed）；文案统一含可辨族别「结构键适用性」+ pointer + 一条可执行出路，与「与「类」语义互斥」族、G1 构图 / 约束族文案互不相等 | 新增 |
| `verify_defs` | 边界 | 空对象与缺省形态：条目层 `{"type":"object","additionalProperties":{}}`（空对象是合法 JSON 对象）⇒ `Ok`；`{"type":"array","items":{}}` ⇒ `Ok`；条目层 `{}` / `type` 缺省且无结构键 ⇒ `Ok`（不受适用性表约束）；`required` 无 `properties` 仍由既有 `required ⊆ properties` 闸拒（不重复判） | 新增 |
| `verify_defs` | 边界 | Q1 层界（值位不判值形状）：值位 `{"type":"object","additionalProperties":true}`（`Store.schema.json` 的 `$defs.SessionEventRecord.properties.event` 形态）照旧 `Ok`；值位 `additionalProperties:false` 亦不因值形状被拒；值位 `{properties, additionalProperties}` 并存维持既有静默（旧 L1 债，本期不动） | 新增 |
| `verify_defs` | 回归 | 判序固定 E → G1 → G4 → 适用性 → G2 值位根：判序不遮蔽四组复跑并补适用性——嵌套 `$defs` / `x-class` 骨架 / 封闭词表三判 / `x-class` + `additionalProperties` 互斥 均先于适用性表；`{"type":"null","allOf":[]}` / `{"type":"null","items":{…}}` 归 E（值域先于 G1 与适用性）；既有判序用例 `{"type":"array","items":{…}}` 翻转 `Ok`（原判 Err），判序锚改用仍违例的 `type:"null"` 形态 | 修改 |
| `verify_defs` | 边界 | 条目层 `type` 值域扩六值：正例逐值 `object` / `string` / `integer` / `number` / `boolean` / `array`（各配形状族合法结构键）+ 缺省；反例拆组——`array` 移出值域反例、改由适用性表断言「缺 `items` 拒 / 带 `items` 过」；`null` / 数组形态 / 空串 / 超长串留在 E 反例 | 修改 |
| `verify_defs` | 异常 | 值位族错位覆面与专属文案退役：`type:"object"` + `items` 错配拒；对象型 `additionalProperties` 过（具名 map）；布尔 `additionalProperties: false` 拒（适用性表「值须 JSON 对象」文案）；`schema.rs` 内 `VALUE_ONLY_KEYS` 与「在条目层没有落点」源串零命中（源码自证）；两族文案分立改在「适用性表值须 JSON 对象」（布尔）与「与「类」语义互斥」（`x-class`）之间断言 | 修改 |
| `verify_defs` | 回归 | 闸数与 doc 源码锚：`validate_schema` 的 doc 块仍列九道闸（`⑨ 复用三闸` 在位、零 `⑩`），保留既有 needle（`骨架判据` / `两键形态` / `落点` / `G1` / `G2` / `G3` / `G4` / `值域` / `键集封闭`），补适用性与 R6 / R7 表述；`validate_schema` 签名零变化 | 修改 |
| `verify_defs` | 回归 | 既有测试夹具随动：`verify_defs值位type值域` 与 `verify_defs值位四个下行口` 的 `$defs.T` 夹具现为 `{"properties":{…}}`（缺 `type`）——新适用性表下 `properties` ⇒ 同层 `type` 必须 `"object"`，夹具须补 `"type":"object"`（`{"$defs":{"T":{"type":"object","properties":{…}}}}`），否则在外层 `$defs.T.properties` 先被适用性表拒、到不了被测的值位 `type` 值域 / 四个下行口；同文件其余 `$defs.T` 带 `properties` 的夹具已含 `type:"object"`（仅此三处缺） | 修改 |
| `verify_key_applicability` | 异常 | 新增私有判据行为（经 `verify_defs` 观测 + `include_str!("schema.rs")` 源码锚）：① union 独占形状位（两层同判：含 `oneOf` / `anyOf` 时同层禁 `type` / `properties` / `required` / `items` / `additionalProperties`）；② `type` 匹配（两层同判：`items` ⇒ `array`；`additionalProperties` / `properties` / `required` ⇒ `object`；缺省 / 错配拒；条目层 `required` 带元素且无 `properties` 时既有 `required ⊆ properties` 闭合闸先行、不重复判，`required` 错配的适用性例走值位）；③ 条目层附加（仅 `Entry`：`array` 必带 `items` 且值须 JSON 对象；`additionalProperties` 值须 JSON 对象；`properties` ∧ `additionalProperties` 互斥）；同一条适用性违例（`{"type":"string","properties":{…}}`、union + 同层 `type`）在条目层与值位均 `Err` 且族别同源；同一条「值须 JSON 对象」违例（`additionalProperties: false`）仅在条目层拒、值位不判（Q1）；`verify_key_applicability` 调用点恰两处（`verify_defs` 逐条目调 `Layer::Entry`、`visit_value` 调 `Layer::Value`，源码自证） | 新增 |
| `normalized_type` | 边界 | 归一 helper 行为（经 `verify_defs` 观测 + 源码锚）：`Layer::Entry` 只认字符串形态（条目层数组形态已被 E 拒）；`Layer::Value` 认字符串形态 ∪ 数组形态唯一非 `null` 项（`["array","null"]` ⇒ `array`、`["object","null"]` ⇒ `object`、`["string"]` ⇒ `string`）；非字符串项 / 多项形态不 panic | 新增 |
| `Layer` | 正向 | 层界谓词：`Layer::Entry` 判值形状（`array` 必带对象型 `items`、`additionalProperties` 值须 JSON 对象、`properties` ∧ `additionalProperties` 互斥）；`Layer::Value` 只判「union 独占形状位 + 同层 `type` 匹配」；两层共用同一谓词单点（源码自证 `enum Layer { Entry, Value }` 与两处调用点） | 新增 |
| `container_shape` | 正向 | `type:"array"`（带对象型 `items`）⇒ `Some("array")`；`type:"object"` ∧ 对象型 `additionalProperties` ⇒ `Some("map")` | 新增 |
| `container_shape` | 边界 | 非容器形态 ⇒ `None`：`type:"object"` 无 `additionalProperties`；`type:"object"` + `properties`；标量四值（`string` / `integer` / `number` / `boolean`）；`oneOf` / `anyOf` union；透传 `$ref` 条目；`type:"object"` + 布尔 `additionalProperties`（`false` / `true`）；非对象值（`null` / 数组 / 字符串 / 数字） | 新增 |
| `container_shape` | 回归 | 判据单点：`api/mod.rs` 内 `pub(crate) fn container_shape(` 恰一处定义；`rust::shape_of`、`ts::type_block`、`def_shape` 三处消费同一 predicate（源码自证，零第二份容器判据） | 回归 |
| `def_shape` | 正向 | 八臂判序 `reexport → class → union → array / map → scalar → object`：逐臂各一例——透传外部 `$ref` ⇒ `reexport`；`x-class` + `type:"object"` ⇒ `class`；`oneOf` 全 `const` ⇒ `enum`、带负载 / 空 union ⇒ `variant`；`type:"array"` ⇒ `array`；`type:"object"` + 对象型 `additionalProperties` ⇒ `map`；标量四值 ⇒ `scalar`；其余 `object`（含 `{"type":"object","properties":{}}`）⇒ `object` | 修改 |
| `def_shape` | 边界 | 判序优先与既有回归：`type:"array"` + `x-class:true` 归 `class`（class 先于 array / map）；`anyOf` 全 `const` 与 `oneOf` 同一判据 ⇒ `enum`；空对象 / 非对象值（`null` / 数组）归 `object`；`$defs` 夹具增 array / map 两条后 `types` 计数 5 → 7 | 修改 |
| `def_shape` | 回归 | 可见性与 doc：`pub(crate) fn def_shape(` 恰一处、`fn def_shape(` 恰一处、MUST NOT 升 `pub fn def_shape(`；`api/mod.rs` doc 判序改八形态（`reexport → class → union → array / map → scalar → object`） | 修改 |
| `rust::render` | 正向 | 三形态容器各出 newtype 元组结构体：`$defs.Tags = {"type":"array","items":{"type":"string"}}` ⇒ `pub struct Tags(pub Vec<String>);`；`$defs.Labels = {"type":"object","additionalProperties":{"type":"string"}}` ⇒ `pub struct Labels(pub BTreeMap<String, String>);`；`$defs.Modes = {"type":"array","items":{"$ref":"#/$defs/Mode"}}` ⇒ `pub struct Modes(pub Vec<Mode>);`（`Mode` 为既有封闭枚举） | 新增 |
| `rust::render` | 正向 | 容器 newtype 的 facet 与标量 newtype 同形：`Debug, Clone, PartialEq` + 条件 `Eq` + wire 面 `Serialize, Deserialize, specta::Type`；零 `Copy` / `Hash` / `Default`；`serde_shape` 走 `_` 臂 ⇒ 零 `#[serde(...)]`；`derive` 行项与序逐项断言 | 新增 |
| `rust::render` | 正向 | 容器元素位完整值位语法：空元素位 / 单元素 / 嵌套 array（`Vec<Vec<String>>`）/ map of array / array of map / 元素位可空 `["string","null"]`（`Vec<Option<String>>`）/ 元素位 `$ref` / 元素位 union / 元素位内联 object 逐形态出合法类型文本、零 panic | 新增 |
| `rust::render` | 回归 | 标量 newtype 四值逐字不变：`string` ⇒ `String`、`integer` ⇒ `i64`（默认）/ `u32` / `u64` / `i32`（数值界经 `integer_type`）、`number` ⇒ `f64`、`boolean` ⇒ `bool`；`type_block` 的 `Shape::Newtype` 臂改经 `value_type(definition, Position::Field, view.common)` 后标量产物逐字复跑 | 回归 |
| `rust::render` | 异常 | 自动构造器收紧与既有断言翻面：带 `additionalProperties` 的 object 不是零字段 object——map 条目 `Labels` 不产 `impl Labels { pub fn new() -> Self { Self } }` 与 `const _: fn() -> super::Labels = super::Labels::new;`；`is_unit_object` / `is_zero_field_object` 均含 `&& !object.contains_key("additionalProperties")`（源码自证）；既有 `render良性对照仍产自动构造器` 的 `additionalProperties` 例随 C3 翻面为「不产构造器」，其余零字段 object 两例与 `render非命中形态零impl` 复跑 | 修改 |
| `rust::render` | 正向 | `needs_map_import` 自动补 import（零改动消费）：产物含 `BTreeMap<` 非注释行 ⇒ 头部 `use std::collections::BTreeMap;`；array 容器条目零 `BTreeMap<` ⇒ 零该 import；注释行（`// 透传自 …`）中的字样不产生 import | 新增 |
| `rust::render` | 边界 | `eq_able` 条件性零改动：array 看元素、map 看值递归——元素 / 值为标量（可 Eq）⇒ 出 `Eq`；元素 / 值为 `number` / 不可解析 `$ref` / 环 ⇒ 不出 `Eq`（零递归 panic）；`Eq` 只与 `PartialEq` 同进同出 | 回归 |
| `rust::render` | 回归 | 源码锚：`shape_of` doc 判序改「union → 容器 → 标量 → 零字段 object → struct」；`shape_of` 在 union 分支之后、`is_scalar` 之前消费 `container_shape`；`Shape` 变体仍五值（`Unit` / `Struct` / `Newtype` / `ClosedEnum` / `PayloadUnion`，零新增变体）；`render` 签名不变 | 修改 |
| `ts::render` | 正向 | 三形态容器出类型别名：`export type Tags = string[];`、`export type Labels = Record<string, string>;`、`export type Modes = Mode[];`——`type_block` 容器分支置 `interface_block` 之前，走既有 `value_type(definition, Position::Field, scope)` 一次产出 | 新增 |
| `ts::render` | 边界 | 容器元素位可空与嵌套：`["string","null"]` 元素位 ⇒ 括号包裹的可空元素数组类型（复用既有 `array_of` 括号处理，括号不可省）；嵌套 array / map / 元素位 `$ref` / 元素位内联 object / 元素位 union 逐形态正确；既有数组元素位优先级用例复跑 | 新增 |
| `ts::render` | 回归 | 非容器形态零随动：标量别名（`is_scalar` / `scalar_type` 不动）；`{"type":"object","properties":{}}` ⇒ `export interface Unit {}`；带字段 object ⇒ interface（零 `readonly`）；union 分支；`$ref` 早返回零本地定义文本（`type_block的ref早返回仍在` 复跑）；`render` 签名不变 | 回归 |
| `ts::render` | 回归 | 源码锚：`type_block` 容器分支消费 `container_shape`；`is_scalar` / `scalar_type` / `interface_block` / `value_type` / `array_of` / `class_blocks` 零改动（`type_block组合关键字零分支` 复跑） | 回归 |
| `rust::scalar_type` | 回归 | 退役源码自证：`rust.rs` 内 `scalar_type` 零命中（含 doc / 注释）；两处 doc 改口（`value_type`「宽度与 `integer_type` 同源」、`integer_type`「`value_type` 单点」）；`"i64"` 字面量计数仍 2（`value_type` + `integer_type`）；既有 `choice_payload零残留且单通路` 的文案去 `scalar_type` 提及、断言不变 | 修改 |
| `Shape` | 回归 | 枚举变体五值不变（`Unit` / `Struct` / `Newtype` / `ClosedEnum` / `PayloadUnion`）；容器条目经 `shape_of` 落 `Shape::Newtype`（复用既有臂，零新增变体）；`facets(Shape::Newtype)` 臂零改动（源码自证） | 回归 |
| `ArchiInterfaceAsset` | 边界 | 零值键可省与缺省四路：既有六形状夹具（无 array / map 条目）仍出恰好六键（六键断言不翻面）；`present = false` / 读失败 / 坏 JSON / 无 `$defs` ⇒ `categories` 空表、其余列逐条不变 | 回归 |
| `ArchiInterfaceAsset` | 正向 | `dto.rs` 类型级 doc 的 `categories` 列举改八形状（`reexport` / `class` / `enum` / `variant` / `scalar` / `object` / `array` / `map`，零值键可省）；字段 doc / 字段集 / 类型形状零改动（`categories: BTreeMap<String, usize>`）；`abstract` 的「六形态判读」零改动（abstract 状态面非 categories 形状分布） | 修改 |
| `validate_schema` / `Layer` | 回归 | 跨模块组合链路（`validate_schema` → `verify_defs` → `verify_value_positions`）：值位新增两个枚举根 R6 / R7——`allOf` 写进 `$defs.T.items` 内、`$defs.T.additionalProperties` 内、两层嵌套 `$defs.T.items.properties.a.allOf` ⇒ 均 `ApiError` 且 pointer 逐处点名 `$defs.T.items.allOf` / `$defs.T.additionalProperties.allOf` / `$defs.T.items.properties.a.allOf`；合法元素位（`$ref` / 可空 `["string","null"]` / 嵌套 array / 内联 object / union 分支）通过；非对象形态（`items: false` / `items: [...]`）不下降零误报 | 新增 |
| `verify_defs` | 回归 | 全深度扫描零改动：容器元素位内 `x-common.degraded` 被全深度标记扫描计入（合法四值通过、词表外值 / 非字符串被拒并点名元素位 pointer）；容器元素位内 `$ref` 被 `collect_nested_refs` / 全深度扫描覆盖（既有嵌套 `$ref` 与值位 `$ref` 兄弟键行为复跑）；`verify_degraded_marks` / `collect_nested_refs` 函数体零改动（源码锚） | 回归 |
| `validate_schema` | 回归 | 跨模块组合链路（`load_contracts` → `validate_schema` → `Contract::from_schema` → `render_target`）：`tests/corpus/emit` 新增容器 case（`Tags` / `Labels` / `Modes` + 同名镜像）过 `load_contracts`（`validate_schema` 同源）→ 双语言产物与金样逐字节一致；`EMIT_CASES` 新增登记且 `generated` case 数断言 4 → 5（`生成物语料目录与登记面互为镜像` 随动）；`DESKTOP_GOLDEN_REWRITE=1` 只重写新增 case、存量 4 case 金样零 diff | 新增 |
| `validate_schema` | 回归 | 契约资产同源与出口面（`lib_test.rs`）：`Archi.schema.json` 在盘且 `properties` 45 键（9 op + 36 类型导出 `$ref`）/ `$defs` 157 项零增删；`$defs.ArchiInterfaceAsset.description` 仍六形状（Q2 后续债，本批零改动）；`lib.i.rs` 生成物不进待测功能取数面，既有契约同源 / 键面零增删断言复跑；crate 根出口面零随动 | 回归 |
| `validate_schema` | 回归 | 存量语料零回归：`tests/golden_test.rs` 既有 DSL / drift 语料与存量 emit 4 case 金样零 diff 复跑（存量零条目层容器与 union 与结构键同对象；`Store.schema.json` 值位布尔 `additionalProperties: true` 在 Q1 层界下不触发值形状判据）；全仓 25 份 `*.schema.json` + corpus schema 逐份过 `validate_schema`（执行门禁，Q1 由本行 `verify_defs` 边界用例兜住同形态） | 回归 |
| 契约面（9 op + 157 具名类型） | 回归 | `lib_test.rs` 新增读盘断言（契约面逐条在案）：`Archi.schema.json` 的 `properties` 内 9 个 `x-function` 键名恰为 `is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` / `load_config`；`$defs` 的 157 个键名逐条在案（与契约声明序一致、零增删零改名）；整份契约文本 `validate_schema("Backend.Core.Archi", text)` ⇒ `Ok`（157 个条目在新适用性表与 R6 / R7 值位根下全数放行）；`reexports = []`（零纯引用条目）；`api:export` 后 `lib.i.rs` 零 diff | 新增 |
| 契约资产同源 | 回归 | `Archi.md` 一句改口在盘（C7，dev-design 相位落盘、实现相位零改动）：`lib_test.rs` 读盘断言「契约面」段含条目层六值 + 具名容器 array / map 落点（`type: "array"` + `items` 必填 / `type: "object"` + 对象型 `additionalProperties`）+ 结构键适用性两层同判 + 值形状只在条目层；旧句「数组与 map 没有具名落点」零命中；既有 `lib_test.rs` 的 `Archi.md` 读盘断言（面地图 / 零「一跳邻居」等）复跑；`Archi.schema.json` 逐字不动（零改动旁证） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 进程边界依赖：无 | 零 fs 写 / 零网络 / 零子进程 / 零 DB：`validate_schema` / `verify_defs` / `container_shape` / `def_shape` / `rust::render` / `ts::render` 全为纯函数（返回 `String` / `Result`）；需临时根的用例沿用既有 RAII `TempDir`（`std::env::temp_dir()` 自建，`TempDir::new(tag)` / `write(relative, content)`） | 全部用例（含 9 op / 157 具名类型的契约面回归行：均为纯函数调用或既有用例复跑） |
| 内部模块：零替身（真实组合） | 跨模块组合用例只用 crate 内部真实调用链（`validate_schema` → `Contract::from_schema` → `verify_mirror` → `render_target` / `dto::interface_asset` / `verify_defs`），不 mock 任何内部模块；`container_shape` / `def_shape` / `render` 直接真调 | 全部用例 |
| `tests/golden_test.rs` 的语料暂存根 | 真实 `EmitStage`（`std::env::temp_dir()` RAII）载入 `tests/corpus/emit/<case>/{models,contracts,repo}`；`load_contracts` / `render_target` 真实执行（同一契约双语言渲染）；零替身 | 新 corpus emit case 与存量 4 case / DSL / drift 语料回归 |
| 环境变量 `DESKTOP_GOLDEN_REWRITE` | 仅在新增 corpus emit case 首次生成金样时置 `1`（存量 4 case 不重写）；测试代码沿用既有 `std::env::var` 读法，不造替身 | 新 corpus emit case 金样登记 |
| 契约与生成物观察面（`Archi.schema.json` / `Archi.md` / `lib.i.rs` / `bindings.ts`） | 不 mock、不手改：`lib_test.rs` 以 `fs::read_to_string` 读盘 `Archi.schema.json`（9 op / 157 `$defs` 逐条在案 + 整份过 `validate_schema`）与 `Archi.md`（C7 改口在盘）作契约资产同源回归锚；生成物不进入待测功能取数面，只在用例观察面被读（`include_str!` / `fs::read_to_string`）；`bindings.ts` 注释行的生成物 diff 属执行门禁（`## 不可测试项 5`） | 契约面逐条在案行 / 契约资产同源行 / `lib_test.rs` 回归锚 |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs`（改：`ENTRY_STRUCTURAL_KEYS` 14 → 16、`ENTRY_TYPE_VALUES` 5 → 6、`VALUE_ONLY_KEYS` 与专属文案退役；新增 `Layer` / `normalized_type` / `verify_key_applicability`；`verify_defs` 逐条目判序插适用性、`visit_value` 同判；`verify_value_positions` 增 R6 / R7；`verify_entry_type` / `verify_entry_key_set` / `x-class` 出路文案改口；doc 判序补适用性与 R6 / R7） | `validate_schema` 行（容器正反例（不含闭合闸例）、零落盘、边界值、同源签名）+ `verify_defs` 行（适用性表两层同判、union 独占、条目层值形状、Q1 层界、判序翻转 / 不遮蔽、`type` 值域扩面、专属文案退役源码锚、闸数 doc、既有夹具随动 `$defs.T` 补 `type:"object"`）+ `verify_key_applicability` / `normalized_type` / `Layer` 行 + 跨模块组合行（R6 / R7 与嵌套 pointer、全深度扫描回归）+ 契约面「契约面（9 op + 157 具名类型）」行（整份 `Archi.schema.json` 过 `validate_schema`） | `design.md` C1 / 修改文件表 `api/schema.rs` 行 / `desktop-archi-api` ADDED「具名容器类型（`$defs` 条目层 array / map）与结构键适用性」与 MODIFIED「接口定义文件的装载校验与写闸」「关键字集、类型映射与错误面」「条目层与值位的键集封闭」 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs`（改：新增 `pub(crate) fn container_shape`；`def_shape` 在 union 块之后插 array / map 两臂并改 doc 八形态） | `container_shape` 行（`Some("array")` / `Some("map")` / `None`、单点定义与三处共用源码自证）+ `def_shape` 行（八臂判序逐臂、判序优先、可见性与 doc 八形态）+ 契约面 `ArchiInterfaceAsset` / `ArchiAssetSet` / `ArchiModuleDetail` 条目行（`categories` 经 `dto` 单点消费 `def_shape`） | `design.md` C2 / 修改文件表 `api/mod.rs` 行 / AC-7 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/dto.rs`（改：`ArchiInterfaceAsset` 类型级 doc 的 `categories` 列举六 → 八，追加 `array` / `map`） | `ArchiInterfaceAsset` 行（八键同源、六键夹具不翻面 / 缺省四路空表、文档列举八形状源码锚、字段集与类型形状零改动、`interface_asset` 逻辑零改动、`abstract` 六形态判读零改动）+ 契约面 `ArchiInterfaceAsset` / `ArchiAssetSet` / `ArchiModuleDetail` / `ArchiModulePage` 条目行（容器条目经资产集与详情页三段透传：`types` 按 `$defs` 声明序 `["Tags", "Labels"]`，非字典序） | `design.md` C2 / 修改文件表 `dto.rs` 行 / Q2 / AC-7 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs`（改：`shape_of` 在 union 之后、`is_scalar` 之前插容器分支复用 `Shape::Newtype`；`type_block` 的 Newtype 臂改经 `value_type`；删 `scalar_type` 并改两处 doc 提及；`is_unit_object` / `is_zero_field_object` 加 `&& !object.contains_key("additionalProperties")`） | `rust::render` 行（三形态 newtype、facet、元素位嵌套、标量四值回归、自动构造器收紧与既有断言翻面、`needs_map_import`、`eq_able`、`shape_of` 判序源码锚）+ `rust::scalar_type` 行（零命中 / 两处 doc 改口 / `"i64"` 计数 2）+ `Shape` 行（五变体零新增、容器落 `Shape::Newtype`）+ 契约面 `Position` / `EmitTarget` / `GeneratedFile` / `GeneratedKind` / `Language` / `ModuleRef` 条目行 | `design.md` C3 / 修改文件表 `api/emit/rust.rs` 行 / AC-5 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts.rs`（改：`type_block` 在 `interface_block` 之前加容器分支，走 `value_type` / `array_of`） | `ts::render` 行（三容器类型别名、元素位可空加括号与嵌套、非容器形态零随动、源码锚）+ 契约面 `Position` / `EmitTarget` / `GeneratedFile` 条目行 | `design.md` C4 / 修改文件表 `api/emit/ts.rs` 行 / AC-6 |

> 说明：`design.md` 修改清单中的测试文件（`api/schema_test.rs` / `api/mod_test.rs` / `dto_test.rs` / `api/emit/rust_test.rs`，以及测试相位新增用例的 `api/emit/ts_test.rs` / `tests/golden_test.rs` / `lib_test.rs` 新断言）已在章节标题右侧列出，不登记本表；零改动既有内部文件（`lib.rs` / `lib.i.rs` / `api/contract.rs` / `api/check.rs` / `api/naming.rs` / `api/emit/mod.rs` / `drift/**` / `graph.rs` / `resolve.rs` / `trace.rs` / `tests/vocabulary_test.rs` 等）未修改也不新增，不登记；`Desktop.GeneratedBindings` 的两份生成物按「无测试变更」登记（`## 不可测试项 3`），不设间接覆盖行；`### 无归属` 文件非被测代码，不登记本表。

---

## 不可测试项

1. **契约 Description 文字滞后（`Backend.Core.Archi` · design Q2 已登记的后续债；一致性核对通过，不阻断按契约派生）**：
   - **契约侧**（`.dev-team/architecture/models/Backend/Core/Archi.schema.json`，在盘 189 677 B、可解析）：`$defs.ArchiInterfaceAsset.description` 仍写 `categories` 六形状 `reexport / class / enum / variant / scalar / object`；本批 9 op 与 157 `$defs` 零增删、零签名 / 类型变化。
   - **design 侧**（`design.md` C2 / C7 / Q2 / 类型定义表 `ArchiInterfaceAsset` 行）：`dto.rs` 的类型级 doc 列举改八形状（追加 `array` / `map`），生成物 `bindings.ts` 的 `ArchiInterfaceAsset` 注释行随动；`Archi.schema.json` 按 AC-8「`.i.rs` 零 diff」+ 契约面零增量全程不动。
   - **处置**：同名同类型核对通过（`ArchiInterfaceAsset` 在 `$defs` 在案、`categories: Record<string, number>` 形状零变化），本项**不是** op / 具名类型不一致——不适用过程 3 的「契约缺口」登记，仅登记为后续契约资产小批（同批改 `.schema.json` description + 刷新 `lib.i.rs` 注释行）。本 change MUST NOT 顺手改 `.schema.json`；`lib_test.rs` 回归行断言其仍六形状（观察面），`dto.rs` 文档八形状由 `ArchiInterfaceAsset` 行为行断言（源码锚）。

2. **crate 内面改动（非契约面，不入 `#### 待测功能`，行为用例在 `#### 用例` 逐条给出）**：`design.md`「crate 内面改动（非契约面）」的 7 个函数（`validate_schema` / `verify_defs` / `container_shape` / `def_shape` / `rust::render` / `ts::render` / `rust::scalar_type` 删除）与 2 个私有类型（`Shape` / `Layer`）及新增私有 helpers（`normalized_type` / `verify_key_applicability`）均不在 `Archi.schema.json` 的 `properties` 导出面（`properties` 45 键 = 9 op + 36 类型导出 `$ref`；`$defs` 157 项零增删）——不是契约 op、也不是契约具名类型。其行为由 `#### 用例` 中以该标识符为测试对象的行承载（`api/schema_test.rs` / `api/mod_test.rs` / `api/emit/{rust,ts}_test.rs` / `tests/golden_test.rs`），**不虚报 op / 类型条目**、不以 grep 源码导出声明替代取数；契约面 9 op / 157 具名类型由前 166 行逐条覆盖。

3. **`Desktop.GeneratedBindings` —— 无测试变更（`纯重构`，公开面不变）**：模型 `entry = "none"`（`resolvedEntry = { path: null, absence: "disabled", problem: null }`，合法终态，零 `apiEntryMissing`）、`api = none`（无接口定义、无契约面）⇒ 按过程纯重构口径不设测试单元、不出章节。三件套：
   - ① **修改意图**：`design.md` 模块 `Desktop.GeneratedBindings` 修改意图 `纯重构`（公开面不变：类型形状与 `bindings.zod.ts` 零差异；仅生成物 `bindings.ts` 的 `ArchiInterfaceAsset` 文档注释行随 `dto.rs` 文档列举六 → 八随动，经 `pnpm run bindings:export` 再生，MUST NOT 手改）。
   - ② **公开面未变的证据**：`dto.rs` 的 `ArchiInterfaceAsset` 字段集与类型形状零改动（`categories: BTreeMap<String, usize>` / `Record<string, number>` 不变）；`bindings.zod.ts` 零差异（`categories` 为 `Record<string, number>`，键集合不编码进 schema）；零新 DTO 类型、零新命令（`DTO_TYPES` / `ARCHI_DTO_TYPES` / `COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 零改动）；前端 `api-panel.tsx` 徽章 `Object.entries(asset.categories)` 泛型渲染、`Desktop.Views.Architecture` 零改动。
   - ③ **保留的既有测试**：既有测试原地保留、零改写、零新增用例——`packages/desktop/src/lib/ipc-contract.test.ts` 的 `ArchiInterfaceAsset.categories` 与 `ArchiInterfaceAsset.reexportedAs` 区块只断言类型字段与 zod 形状（不读文档注释行），`src/types/generated/bindings.zod.check.ts` 编译桩零改动；`packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs` 的 `six_shape_root` 六形状夹具在「零值键可省」口径下仍出恰好六键、断言不翻面；`src/views/architecture/hooks/use-archi-module.test.ts` 的六键透传断言（`Record<string, number>` 任意键）不翻面。`bindings:export` 幂等与生成物 diff 人工 review 属执行门禁（本项 5）。

4. **`### 无归属` 与版本 / 规格纪律（AC-9 / AC-7）**：`packages/desktop/package.json` 的 `version` `0.7.99` → `0.7.100`（`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随、`src-tauri/Cargo.toml` 的 `version = "0.1.0"` 行不随动）——仓库无「断言版本号」的测试约定，`package.json` 亦不落任何元素 `path` ⇒ 无单测路径；`openspec/specs/{desktop-archi-api,desktop-archi-agent,desktop-ipc-type-bindings}/spec.md` 的 `categories` 六键 → 八键表述随 delta 归档合并属规格文本与归档动作 ⇒ 无单测；`openspec/changes/archi-named-array-type-export/**` 文稿只读 ⇒ 无单测；`.dev-team/architecture/models/Backend/Core/Archi.schema.json` 零改动 / `Archi.md` 一句改口（C7，dev-design 相位已落盘、实现相位零改动）由 `Backend.Core.Archi` 章契约资产同源读盘核对行承接（不另立文件级章节）。

5. **执行门禁（非单元测试）**：AC-5 的 `cargo check` 通过；AC-6 的 `tsc --noEmit` 通过；AC-7 的 `pnpm run bindings:export` 后 `bindings.ts` 仅 `ArchiInterfaceAsset` 文档注释行随动、类型形状与 `bindings.zod.ts` 零差异（`git diff` 人工核对，生成物 MUST NOT 手改）；AC-8 的全仓 `*.schema.json` 与 `tests/corpus/**` 逐份 `validate_schema` 存量扫描（设计实测存量仅 `Store.schema.json` 值位布尔 `additionalProperties: true` 一处命中——Q1 层界下零回归，由 `verify_defs` 边界用例承载；全仓扫描本身为执行门禁）、`api:export` 后 `.i.rs` / `.i.ts` 零 diff（含 `lib.i.rs`）、新金样以 `DESKTOP_GOLDEN_REWRITE=1` 仅重写新增 case（存量 4 case 零回归由 `tests/golden_test.rs` 复跑承载）；`cargo test --workspace` / `vp test` 全绿属执行门禁跑道，不在本相位复制命令串。

6. **`### 禁止修改文件`（4 组，零改动面，零测试单元）**：`Backend.Infra.AgentRuntime`（`./packages/desktop/src-tauri/crates/infra/agent/` 全部 83 文件；`archi-knowledge.md` 无受影响表述、`archi_tool_test.rs` 的 `six_shape_root` 六键断言不翻面）、`Backend.Infra.ArchiRuntime`（`./packages/desktop/src-tauri/crates/infra/archi/` 全部 10 文件）、`Backend.Shell`（`./packages/desktop/src-tauri/src/` 全部 50 文件；IPC 命令面零改动、`categories` 仍 `Record<string, number>`）、`Desktop.Views.Architecture`（`./packages/desktop/src/views/architecture/` 全部 57 文件；`api-panel.tsx` 徽章泛型渲染八键自动成立）——全部零 diff、无测试单元；`Desktop`（`src/lib/ipc-contract.test.ts` 等）与前端既有测试零改动复跑。

7. **架构盘点与拓扑零改动（AC-9）**：不新建元素、不新增 / 改动边（所有改动在元素内部）；`.dev-team/architecture/graph/model/*.toml` 逐字不动；`archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors`、`artifacts` 三列保持全空（design Q3 记录的存量噪声漂移非本变更引入，实现相位以实测为基线比对「不新增」）——静态与 `archi_check` 读数（仓库无读真实模型文件的单测约定，`tests/golden_test.rs` 语料回归只作间接确认）；模型声明文件逐字不动。






