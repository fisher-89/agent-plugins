# 测试设计: defs-entry-key-closure-gate

> **输入**: 本目录 `proposal.md`（AC1–AC10）、`design.md`（C1–C8、四张封闭集、遍历器形状、首命中判序、错误面族、`D-a`…`D-l`）、`specs/desktop-archi-api/spec.md`（ADDED ×1 + MODIFIED ×6）、`specs/desktop-archi-api-check/spec.md`（ADDED ×1 + Module Contract 增量 ×1）。
> **范围**: 只设计单元测试范围与公共 API 签名；不写测试命令细节。静态脚本（`cargo fmt` / `cargo clippy` / `pnpm api:export` / `pnpm api:check` / `bindings:export` / `git status` 一类机械步骤）由桌面端执行，本相位不重复执行、不复制命令串。
> **测试范围**: `crates/core/archi` 的 crate 内单元测试，测试文件是与源同目录的 sidecar `*_test.rs`（经 `#[cfg(test)] mod <名>_test;` 挂在对应源模块尾部）。
> **框架与断言（实测）**: Rust 2021 workspace，运行器 `cargo test`（rustc 内建 harness），无外部断言库——断言一律 `assert!` / `assert_eq!` / `assert_ne!` + 中文失败消息；语料用 `serde_json::json!` 与原始 `&str`；源码自证用 `include_str!("<源文件>")` 读同 crate 的 `.rs` 文本（渲染器侧另有既有辅助 `function_body(source, "fn type_block(")`）。零新测试框架、零新依赖、零 `Cargo.toml` 条目变化。
> **命名与迭代**: 用例名沿用既有中文短语式 `fn`（`#[test]` 一项一函数）；表驱动 / 参数化用例在单函数内用数组逐臂断言。
> **左侧为什么是模块根**: `Backend.Core.Archi` 是 package 元素且 `api = declared`，模块根 `packages/desktop/src-tauri/crates/core/archi/`；其接口定义 `.dev-team/architecture/models/Backend/Core/Archi.schema.json` 在盘（1819 B），只声明两个纯标量 op（`is_identifier` / `is_fqn`）、`$defs` 为零具名类型。故每个 per-file 章节的左侧写模块根；`#### 待测功能` 以契约面两 op 为下限，另取 `design.md`「公共函数 / API」与「crate 内导出」两表钉死的落点条目（本变更加的是内部闸，公开面零 delta）。
> **契约资产核对（3f）**: 模块文档 `.dev-team/architecture/models/Backend/Core/Archi.md`（17277 B，已在工作树落地）、接口定义 `.dev-team/architecture/models/Backend/Core/Archi.schema.json`（1819 B，零改动）、模型声明 `.dev-team/architecture/graph/model/02-backend-core.toml`（零 delta）三份**均在盘** ⇒ 无缺失契约资产。
> **验收范围表形态**: 3 列 `AC ID | 验收条件 | 被测文件或模块`（模板固定，MUST NOT 加列）。测试文件不再单列一列，而是以「源文件 -> 测试文件」映射对写在第三列（与 `## 单元测试` 的 `### <模块根> -> <测试文件>` 标题双向对应）；逐条「覆盖方式」降为表下注记，实质内容落各 per-file 章节的 `#### 用例` 表。

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 10 条 AC。第三列 = 「源文件 -> 测试文件」映射对（可多值，全路径相对项目根）；
     无单元测试面的纯静态 / 逐字节 diff / 文档面 AC 落「—（见不可测试项 N）」。
     9 个测试文件各在 `## 单元测试` 有一节 `### <模块根> -> <测试文件>` 章节，双向无缺失。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|-------|---------|----------------|
| AC1 | **条目层键集与 `type` 值域**：允许集内的键组合成一个条目时 `Ok`；表外键逐键参数化各 `Err`，文案点名 `$defs.<T>.<key>` + 族别（构图 / 约束）+ 一条可执行出路；条目层 `items` / `additionalProperties` 落**专属文案**（不落通用族）；`type: "array"` / `"null"` / `["object","null"]` 各 `Err` 并指向「容器写进字段位 / 参数位」；`{object,string,integer,number,boolean}` 与缺省全过 | `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs` |
| AC2 | **值位封闭**：R1–R5 五个根与四个下行口各一反例 `Err`（pointer 逐处点名），`x-function` 内层的 `params[].name` / `async` / `owner` **不被**判未知键；值位 `enum` 数组 `Err` 且出路指 `oneOf` + `const`；值位合法八形态（内联 object / `array` + `items` / map / `$ref` + 注记 / 数值界 / `type: "null"` / `["string","null"]` / 映射信封）全过，且内联 object 的产物仍是 `serde_json::Value` / `Record<string, unknown>`；映射键从规则表派生（`outcome` 换表外键即 `Err`），`bootstrap` 对返回 `Outcome<T>` 的符号所起草 schema 能原样过写闸 | `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs` |
| AC3 | **透传条目与本地 alias**：`$ref` + 任一注记键（五词逐个）⇒ `Ok` 且被判为透传（`types` 面零、`reexports` 面有它、生成物零本地定义）；`$ref` + 任一结构关键字 ⇒ `Err` 且文案并列注记集；本地 `#/$defs/<名>` ⇒ `Err` 并给「直接写 `$ref`」的出路；`oneOf` + `anyOf` 并存两层各 `Err` | `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/contract.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/contract_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/check.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/dto.rs -> packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/emit/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/emit/mod_test.rs` |
| AC4 | **判序与不遮蔽**：四子闸与既有五条 `$defs` 规则、`x-class` 骨架、封闭词表三判**各自独立可判**（单独保留任一条仍 `Err`、文案互不相等）；并存时按固定序报先命中者；`x-class` + `additionalProperties` 命中「与类语义互斥」、非类条目命中「条目层无 map 落点」，两族文案不相等；`validate_schema` 的**闸条数仍九道**（清单 doc 块可判） | `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs` |
| AC5 | **存量零回归（硬闸）**：在盘 13 份 `.schema.json` + `archi/tests/corpus/**` 的那 1 份 schema（合计 14 份）全过 `validate_schema`；`api:export` 后 `INDEX.toml` 与全部 `.i.*` 逐字节不变（含头注释）；`api:check` 零差异、退出码 0 | `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs`；逐字节 diff / 命令退出码见不可测试项 2 |
| AC6 | **判据词汇零变化**：`ArchiApiFindingKind::ALL` 长度 10、`severity()` 三档、`category` 七值、`REPORT_VERSION = 3` 逐字不变；`apiFindings` 读数与基线（35 条 `docMissing`）逐字相同；`archi_api check` 的 `mismatched` / `orphaned` / `missing` 仍全空 | `packages/desktop/src-tauri/crates/core/archi/src/api/check.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs`；工作区读数与 CLI 三列见不可测试项 3 |
| AC7 | **谓词单点**：透传谓词定义恰一处；6 个消费面全部经它（源码断言：`fn` 定义 1 处，`declared_types` / `Contract::from_schema` / `local_defs` / `reexport_defs` / `def_shape` / `dto` 各 1 处调用，`is_pure_ref_alias` 与 `len() == 1` 零残留）；两处渲染期「含 `$ref` 早返回」仍在（MUST NOT 删）；注记集常量只定义一次 | `packages/desktop/src-tauri/crates/core/archi/src/api/check.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/contract.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/contract_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/emit/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/emit/mod_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/dto.rs -> packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts_test.rs` |
| AC8 | **渲染器零分支**：`emit/{rust,ts}.rs` 内 `"allOf"` / `"patternProperties"` / `"if"` / `"then"` / `"pattern"` / `"unevaluatedProperties"` 字面量零命中（源码自证）——闸挡在装载期、渲染期不兜底 | `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs` |
| AC9 | **契约面与债表**：`.dev-team/architecture/models/Backend/Core/Archi.schema.json` 逐字节不变（仍两 op / 零类型）；`Archi.md` 增且只增一条不变量（零导出名、零判据长表）；spec delta 里的已知静默清单 L1 四行 + L2 三行逐项在案 | `packages/desktop/src-tauri/crates/core/archi/src/api/contract.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/contract_test.rs`（`is_identifier` 零回归）、`packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs`（`is_fqn` 零回归）、`packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs`（crate 根两 op 可达）；字节不变与文档 / 债表文本事实见不可测试项 4 / 5 / 6 |
| AC10 | **改动集与版本**：`git status --porcelain` 的改动集 ⊆ 本提案「变更范围」所列文件（另加本 change 目录全量）；`packages/desktop/package.json` version 恰 0.7.36 → 0.7.37；`src-tauri/Cargo.toml` 逐字不变；`openspec/specs/**` 基线零改动（delta-only）；delta 形态合规 | —（改动集 / 版本行 / 规格文本的静态门，见不可测试项 1 / 7） |

> **覆盖方式归处**（原「覆盖方式」列降为表下注记；实质判据一律落各 per-file 章节的 `#### 用例` 表，不在本表复述第二次）：
> - **AC1 / AC4** → `schema_test.rs` 的 `verify_defs()` 用例组：允许集组合正例、构图族 / 约束族逐键反例、`items` / `additionalProperties` 专属文案、E 五值与缺省通过 / `array`·`null`·数组形态各拒、四组「既有违例 + 新违例」判序对拍、两族文案不相等、`validate_schema` 闸数九道（`include_str!("schema.rs")` 源码锚）。
> - **AC2** → `schema_test.rs` 的 G2 用例组（R1–R5 五根 + 四下行口逐处 pointer、`x-function` 内层零误伤、值位 `enum` 与 `type` 值域、映射键从 `meta().common` 派生）；`mod_test.rs` 的 `bootstrap()` 闭环三例（`Outcome` 草稿原样过写闸 / 表外键反例 / 三种返回值的草稿值位形态）。
> - **AC3** → 五份的透传面用例：`schema_test.rs`（G3 正反例 + B1 本地 alias 判死 + G4 两层）、`contract_test.rs`（注记集五项 / `is_reexport_entry` 真值表 / `Contract::from_schema` 二分）、`check_test.rs`（`declared_types` 六形态）、`dto_test.rs`（`assets.interface` 二分成 `reexports`）、`emit/mod_test.rs`（`local_defs` / `reexport_defs` 分流）。
> - **AC5** → `schema_test.rs` 的一条 fixture 驱动（`CARGO_MANIFEST_DIR` 上溯仓库根 + `foundation::layout::archi_models_dir()`，遍历 13 份在盘 + 1 份 corpus，零手抄）；逐字节 diff 与退出码归不可测试项 2。
> - **AC6** → `check_test.rs` 的 `severity()` 词汇零变化一行（`ALL` 十值 / 三档 / `category_of()` 七值 / 两支首错序 2 步与 4 步 / `occurrences.line = 0`）；工作区读数归不可测试项 3。
> - **AC7** → 六消费面的源码锚重算，分布 7 份测试文件（五个含消费面的文件 + 两个渲染器文件）：`check_test.rs`（计数锚「定义 1 + 调用 6」与 `is_pure_ref_alias` / `len() == 1` 零残留）、`contract_test.rs`（`ANNOTATION_KEYS` 定义恰 1 处 + 唯一读者）、`emit/mod_test.rs` / `mod_test.rs` / `dto_test.rs`（各消费面点名）、`emit/rust_test.rs` / `emit/ts_test.rs`（两处「含 `$ref` 早返回」仍在）。
> - **AC8** → `schema_test.rs` 的 `type_block()` 源码自证一行 + `rust_test.rs` / `ts_test.rs` 的各一条零字面量与零分支用例（直调渲染器，不兜底）。
> - **AC9** → `contract_test.rs`（`is_identifier` 边界零回归）+ `paths_test.rs`（`is_fqn` 边界零回归）+ `mod_test.rs`（crate 根 `crate::is_fqn` / `crate::is_identifier` 可达）；契约资产三份在盘已在文首核对；字节不变与 `Archi.md` / 债表文本事实归不可测试项 4 / 5 / 6。
> - **AC10** → 无单元测试面（版本行是发布纪律常量，仓库无既有版本断言），见不可测试项 1 / 7。

---

## 单元测试

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs

装载期四子闸的主战场：G1 / E / G2 / G4 的判据与族别文案、G3 的 `$ref` 兄弟键改写与 B1 的本地 alias 判死、首命中判序、闸数九道、存量零回归驱动，以及 AC8 的渲染器零字面量自证。

#### 待测功能

- verify_defs(): 条目层键集封闭（G1）——允许集内组合通过，表外键按族逐键 `Err`
- verify_defs(): 条目层 `items` / `additionalProperties` 的专属文案（值位族错位，不落通用族）
- verify_defs(): 条目层 `type` 值域封闭（E）——五值 ∪ 缺省通过，`array` / `null` / 数组形态各拒
- verify_defs(): 值位根 R1–R5 与四个下行口的键集封闭（G2）
- verify_defs(): 值位 `type` 值域与数组形态判定、「值位 `enum` 数组」拒收
- verify_defs(): 值位允许集的映射规则键从 `common.json` 派生（经 `protocol_key` 归一）
- verify_defs(): 透传条目兄弟键封闭（G3）与本地 alias 判死（B1）
- verify_defs(): `oneOf` 与 `anyOf` 不并存（G4，条目层与值位同判）
- verify_defs(): 首命中判序——四子闸不遮蔽既有五条 `$defs` 规则 / `x-class` 骨架 / 封闭词表三判
- validate_schema(): 四子闸经 ⑨ 生效、闸条数仍九道、doc 块与判据同批
- validate_schema(): 存量零回归驱动（13 份在盘 + corpus schema，零手抄）
- type_block(): 组合与约束关键字零渲染分支（源码自证，覆盖 `emit/rust.rs` 与 `emit/ts.rs`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| verify_defs(): G1 正例 | 正常 | 允许集结构键组合成一个条目（`type` + `properties` + `required` + `oneOf` + `default` + 数值界 + `x-class` + `x-constructor` + `x-static`）⇒ `Ok`；`$ref` + 五注记逐个 ⇒ `Ok` | 参数化 |
| verify_defs(): G1 构图族 | 异常 | `allOf` / `not` / `if` / `then` / `else` / `dependentSchemas` / `dependentRequired` / `dependencies` / `patternProperties` / `propertyNames` / `unevaluatedProperties` / `prefixItems` / `contains` / `minContains` / `maxContains` 逐键 ⇒ `Err`，文案点名 `$defs.<T>.<key>` + 构图族别 + 一条出路 | 参数化 |
| verify_defs(): G1 约束族 | 异常 | `pattern` / `format` / `minLength` / `maxLength` / `minItems` / `maxItems` / `uniqueItems` / `multipleOf` / `minProperties` / `maxProperties` 逐键 ⇒ `Err`，文案点名约束族别（与构图族文案不相等） | 参数化 |
| verify_defs(): G1 值位族错位 | 边界 | 条目层 `items`（对象 / 数组 / 布尔三形态）与 `additionalProperties`（对象 / 布尔两形态）⇒ 专属文案（含「条目层没有落点」且不含两族词），与通用未知键文案不相等 | 参数化 |
| verify_defs(): G1 未归类表外键 | 边界 | 不在两族清单内的表外键（`result` / `$anchor` / `x-owner`）仍 `Err`（判定是 allowlist 而非黑名单），文案走未归类措辞 | 参数化 |
| verify_defs(): G1 值形态边界 | 边界 | 同一表外键的值取 `null` / `false` / `""` / 千字符超长串 / 嵌套对象 / 数组 ⇒ 逐形态 `Err` 且零 panic（判据只看键） | 参数化 |
| verify_defs(): E 正例 | 正常 | `{object, string, integer, number, boolean}` 逐值 + `type` 缺省 ⇒ `Ok` | 参数化 |
| verify_defs(): E 反例 | 异常 | `type: "array"` / `"null"` / `["object","null"]` / `["string"]` / `""` / 千字符超长串 ⇒ `Err`，点名 `$defs.<T>.type` 并指向「容器与可空写进值位」 | 参数化 |
| verify_defs(): 判序 E → G1 | 边界 | 同一条目同时带 `type: "array"` 与 `items` ⇒ 文案归 E；同时带 `type: "null"` 与 `allOf` ⇒ 归 E（值域先于键集） | 组合 |
| verify_defs(): G2 五个根 | 异常 | `allOf` 分别写进 R1 `params[].schema` / R1 `returns` / R2 数据字段 / R2 函数指针字段 `returns` / R3 构造入口 `params[].schema` / R4 静态方法 `returns` / R5 `oneOf[0]` / 三层嵌套 `properties.a.properties.b` ⇒ 八次 `Err` 且 pointer 逐处点名 | 参数化 |
| verify_defs(): G2 四个下行口 | 异常 | 值位 `properties.<f>` / `items` / `additionalProperties` / `anyOf[0]` 各一反例（`pattern` / `allOf`）⇒ `Err`，pointer 分别含 `.properties.` / `.items` / `.additionalProperties` / `.anyOf[0]` | 参数化 |
| verify_defs(): G2 签名内层零误伤 | 正常 | `x-function` 内层的 `params[].name` / `async` / `owner` / `description` 不被判未知键（枚举式根，非纯递归） | 单例 |
| verify_defs(): G2 值位 `enum` | 异常 | 值位 `{"enum": ["a","b"]}` ⇒ `Err` 且出路指 `oneOf` + `const`；对照 `{"const": "a"}` 与 `oneOf` 的 `const` 分支 ⇒ `Ok` | 组合 |
| verify_defs(): G2 值位 `type` 值域 | 边界 | `array` / `null` / `["string","null"]` / `["string","null","null"]` 通过；`["string","integer"]` / `["null"]` / `[1]` / `""` 各 `Err`，文案指出「多类型联合拆两处」与「纯 null 写 `"type": "null"`」 | 参数化 |
| verify_defs(): G2 映射键派生 | 边界 | 对 `meta().common` 每条规则名经 `protocol_key` 归一后的键逐个在值位合法；`{"x-common": …, "outcome": …}` 信封 `Ok`；把 `outcome` 换成表外键 `result` ⇒ `Err` | 参数化 |
| verify_defs(): G2 值位 `$ref` 兄弟键 | 异常 | 值位 `{"$ref": "#/$defs/T", "type": "null"}` / `+ "properties"` / `+ "oneOf"` ⇒ `Err`；`{"$ref": "#/$defs/T", "description": …}` ⇒ `Ok`（与条目层同一措辞族） | 参数化 |
| verify_defs(): G3 正例 | 正常 | 纯外部 `$ref` 与「`$ref` + 五注记逐个」及「五注记并存」⇒ `Ok` | 参数化 |
| verify_defs(): G3 反例 | 异常 | `$ref` + 任一结构键（`type` / `properties` / `default` / `minimum` / `oneOf` / `x-class` / `x-constructor` / `x-static`）⇒ `Err`，文案含「结构关键字」字样 + 注记集五项 + 出路 | 参数化 |
| verify_defs(): B1 本地 alias | 异常 | `{"$ref": "#/$defs/A"}` 与 `{"$ref": "#/$defs/A/properties/y"}` ⇒ `Err`，点名本地别名与原文、出路「同文件复用直接写 `$ref`」；既有 target 形态文案（`#/properties/x` / `#/items` / `#/allOf/0`）逐字保留 | 参数化 |
| verify_defs(): G4 两层 | 异常 | 条目层同带 `oneOf` 与 `anyOf` ⇒ `Err`；值位同带 ⇒ `Err`；文案点名并存两键 + 「只留一个」；只剩一个时两侧仍 `Ok` | 组合 |
| verify_defs(): 判序不遮蔽 | 异常 | `{嵌套 $defs + allOf}` 先报嵌套、`{x-class 缺 type + allOf}` 先报 `type`、`{条目顶层 enum + allOf}` 先报 `enum` 退役、`{x-class + additionalProperties}` 先报「与类语义互斥」；各自去掉既有违例后才落到新子闸文案 | 表驱动 |
| verify_defs(): 两族文案分工 | 边界 | `x-class` + `additionalProperties` ⇒「与类语义互斥」；非类条目 + 同键 ⇒「条目层没有 map 落点」；两串不相等且同指「容器写值位」 | 组合 |
| validate_schema(): 闸数九道 | 正常 | doc 块的 ⑨ 含四子闸表述、闸清单仍九项；三条既有 needle（`骨架判据` / `两键形态` / `落点`）仍在（`include_str!("schema.rs")` 源码锚，既有用例 `schema闸九别名与doc随动` 不删断言） | 单例 |
| validate_schema(): 存量零回归 | 正常 | 由 `CARGO_MANIFEST_DIR` 上溯仓库根、经 `foundation::layout::archi_models_dir()` 派生模型目录，遍历 13 份 `*.schema.json` 与 corpus 的 1 份，逐份 `validate_schema(fqn, text)` ⇒ `Ok` | 表驱动 |
| verify_defs(): 既有语料改判 | 边界 | 四组：`verify_defs的ref只能指顶层` 的本地臂翻 `Err`；`verify_defs同类型只定义一次` 的本地 alias 正例改外部透传；`verify_defs空与边缘形态` 的 `minLength` / `pattern` 翻 `Err` 而 `anyOf` 仍 `Ok`；`verify_defs的新三判排在既有规则之后` 与 `verify_class_key_positions非类条目四形态` 的本地 alias 臂换外部 `$ref`（落点文案断言逐字保留） | 表驱动 |
| verify_defs(): 归因改判 | 边界 | `items` 内的 `x-static` 此刻由 G2 先命中（pointer 仍含 `params[0]` 与 `items`）；`x-function` 内层 / 条目更深层 / `x-static` 嵌套三处仍由落点闸命中 | 组合 |
| type_block(): AC8 源码自证 | 正常 | `emit/rust.rs` 与 `emit/ts.rs` 内 `"allOf"` / `"patternProperties"` / `"if"` / `"then"` / `"pattern"` / `"unevaluatedProperties"` 字面量零命中 | 参数化 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| （无） | 零 mock：接口定义文本手写（`json!` / 原始 `&str`）+ 真实 `serde_json` 解析；`paths::ref_relative` / `paths::schema_rel` 真实计算 | 全部判据用例 |
| `common.json`（映射规则表） | **不引入替身**：`meta()` 是 `include_str!` 编译期纯函数，不可运行期替换（MUST NOT 为可替换性加注入）。映射键派生用两种等价可执行事实表达——「对 `meta().common` 每条规则名逐条断言其 `protocol_key` 归一键在值位合法」+「表外键 `result` ⇒ `Err`」 | G2 映射键派生用例 |
| 在盘模型目录（真实磁盘） | 真实读盘（不 mock）：用 `env!("CARGO_MANIFEST_DIR")` 上溯仓库根 + `foundation::layout::archi_models_dir()` 派生路径（MUST NOT 手拼 `.dev-team` 字面量） | 存量零回归驱动 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/contract_test.rs

注记集切片与两个谓词的**持有处**（C1）：切片只定义一处、`is_annotation_key` 是它的唯一读者、`is_reexport_entry` 是透传分类的唯一真值来源，`Contract::from_schema` 的 `types` / `reexports` 二分随之换判据（`reexport_target` 第二道门槛逐字不变）。契约面 op `is_identifier` 也落在本文件。

#### 待测功能

- is_identifier(): 契约面 op——七族名字闸的唯一判据（合法 / 非法边界零回归）
- is_annotation_key(): 注记集切片的唯一读取点（五项真、表外假）
- is_reexport_entry(): 透传条目唯一判据（含 `$ref` ∧ 其余键 ⊆ 注记集；非对象 ⇒ `false`；值类型不参与）
- Contract::from_schema(): `types` / `reexports` 二分改读同一谓词

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| is_annotation_key(): 五项 | 正常 | `description` / `$comment` / `title` / `examples` / `x-common` 逐个真 | 参数化 |
| is_annotation_key(): 表外 | 边界 | `type` / `properties` / `oneOf` / `default` / `minimum` / `x-class` / `x-constructor` / `x-static` / `items` / `additionalProperties` / `""` / `Description`（大小写）逐个假 | 参数化 |
| is_reexport_entry(): 真臂 | 正常 | 单键外部 `$ref`；`+ description` / `+ $comment` / `+ title` / `+ examples` / `+ x-common`；五注记并存 ⇒ 全 `true` | 参数化 |
| is_reexport_entry(): 值类型不参与 | 边界 | `{"$ref": null}` / `{"$ref": 0}` / `{"$ref": true}` ⇒ 仍 `true`（分类不看值类型，名字合法性归写闸） | 参数化 |
| is_reexport_entry(): 结构键假臂 | 异常 | `$ref` + `type` / `properties` / `oneOf` / `default` / `x-class` ⇒ `false`（不构成透传条目） | 参数化 |
| is_reexport_entry(): 非对象与无 `$ref` | 边界 | `""` / `1` / `[]` / `null` / `{}` / `{"type": "object"}` / `{"properties": {}}` ⇒ `false` | 参数化 |
| Contract::from_schema(): 二分 | 正常 | `$ref` + `description` ⇒ `types` 零且 `reexports` 有它（目标可反查）；纯外部 `$ref` ⇒ `reexports`；带 `properties` 的定义 ⇒ `types`（既有用例 `透传与类型按纯alias二分` 的三臂逐字保留） | 表驱动 |
| Contract::from_schema(): 本地 alias | 边界 | 本地 `#/$defs/X` ⇒ 两表皆无（`reexport_target` 第二道门槛逐字不变，既有行为零漂移） | 单例 |
| Contract::from_schema(): 退化输入 | 边界 | `$defs {}` / 缺 `$defs` / 条目为标量 / 条目为数组 ⇒ 三表空、零 panic（既有用例 `空schema投影为零` 不删断言） | 参数化 |
| is_identifier(): 边界 | 边界 | 合法（`a` / `_x` / `A1_b` / 千字符合法串）与非法（`""` / `1a` / `a-b` / `a.b` / `a b` / emoji / 含 `\n`）逐值（既有用例 `可见性供写闸与link复用` 的六形态逐字保留） | 参数化 |
| is_annotation_key(): 常量单点 | 正常 | 源码锚：`ANNOTATION_KEYS` 定义恰 1 处、`is_annotation_key` 是切片的唯一读者、`schema.rs` / `check.rs` / `dto.rs` 内五注记不另抄一份表 | 单例 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| （无） | 零 mock：`serde_json::json!` 直接构造 `$defs` 值，`paths::ref_relative` / `paths::leaf_name` 真实计算透传前缀（MUST NOT 手算 `../` 层数） | 全部用例 |
| `FILE`（接口文件路径） | 字面量常量（既有形态），不 mock | 错误面 / 投影字段断言 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs

判据面唯一受影响处：`apiMissing` 的类型面改读同一透传谓词（`is_pure_ref_alias` 退场），判据词汇与求值序零变化。本文件同时承载 AC7 的计数锚重算。

#### 待测功能

- check(): `apiMissing` 的类型面只对本地定义求值（透传条目退出声明集、注记不改变分类）
- declared_types(): 过滤面改读同一透传谓词（六形态边界按新判据重写）
- check(): 源码锚——透传谓词单点（定义 1 处 + 六消费面各 1 处，`is_pure_ref_alias` 与 `len() == 1` 零残留）
- category_of(): 七值分组不变
- severity(): 判据词汇零变化——`ALL` 十值、三档、`category` 七值、`REPORT_VERSION = 3`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| declared_types(): 六形态边界 | 边界 | `$ref` + 五注记逐个 ⇒ 不进声明集；纯 `$ref` ⇒ 不进；`$ref` + 结构键 ⇒ 非透传（但装载期即拒，判据面收不到）；无 `$ref` 的四种定义（`type: object` / `oneOf` / 标量 / 空对象）⇒ 进声明集 | 参数化 |
| check(): 注记与 `$ref` 并存 | 正常 | 透传条目带 `description`、代码侧不导出该名 ⇒ 零 `apiMissing`；删掉注记再跑 ⇒ 两次 `apiFindings` 读数逐字相同（`occurrences` 零该名） | 组合 |
| declared_types(): 退化输入 | 边界 | `$defs` 缺席 / 非对象 / 空表 ⇒ 声明集空、零 panic | 参数化 |
| severity(): 词汇零变化 | 正常 | `ALL` 长度 10、`severity()` 三档（`error` 恰 `apiMissing` + `apiSignatureMismatch`、`off` 恰 `apiUndeclared`）、`category_of()` 七值、两支首错序（none 2 步 / declared 4 步）与 `occurrences.line = 0` 逐字不变 | 表驱动 |
| check(): 源码锚重算 | 正常 | `is_reexport_entry(` 计数 = 定义 1 + 调用 6（`declared_types` / `Contract::from_schema` / `local_defs` / `reexport_defs` / `def_shape` / `dto`）；`fn is_pure_ref_alias` 与 `len() == 1` 全仓零命中；六消费面逐条点名（既有用例 `三消费者一份判据` 的断言按新事实重算，MUST NOT 放宽计数或删断言） | 表驱动 |
| check(): 坏形态在装载期停摆 | 异常 | 本地别名 / `$ref` + `type` 的 schema 经 `validate_schema` ⇒ `Err`，判据面零 `apiFindings`（MUST NOT 产半真报告） | 参数化 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| （无） | 零 mock：`Fixture` 临时目录真实落盘（模型 toml + 派生 md + 接口 schema + 源文件），`ApiCheckInput` 由真实夹具装配（既有形态） | 判据用例 |
| 源码文本 | 真实文件文本（`include_str!` 读 `check.rs` / `contract.rs` / `../dto.rs` / `emit/mod.rs` / `mod.rs`），零替身 | 源码锚用例 |
| `common.json` | 不替换：`meta()` 编译期内嵌；`severity()` / `category` 只读常量 | 词汇零变化用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs

两件事：`bootstrap` 双草稿的落盘闭环（R-13 的硬锚——草稿自己起草的 `Outcome` 信封必须能过写闸），以及 `def_shape` 的 `reexport` 类目改读同一谓词（本地 alias fixture 必须换成真透传）。

#### 待测功能

- bootstrap(): 双草稿直接过写闸——返回 `Outcome<T>` 的符号所起草 schema 原样过 `validate_schema`（映射键派生自规则表）
- def_shape(): `reexport` 类目改读同一谓词（判序 `$ref` → `x-class` → union → 标量 → object 不变）
- load_contracts(): 本地 alias 条目在装载期停摆（零半真报告、零生成物）
- render_all(): 分类计数与生成物在同源谓词下逐字不变（`reexport = 1`）
- is_fqn(): 契约面 op 经 crate 根可达（零回归）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| bootstrap(): 闭环正例 | 正常 | 元素含 `pub fn fetch() -> Result<String, String>` ⇒ 草稿 `returns` 落 `{"x-common": …, "outcome": …}` 且 `validate_schema` 原样 `Ok`（`outcome` 键派生自规则表） | 单例 |
| bootstrap(): 闭环反例 | 异常 | 把草稿里的 `outcome` 键字面替换为表外键 `result` ⇒ `validate_schema` `Err`（映射键只能源自规则表，零第二份清单） | 单例 |
| bootstrap(): 草稿值位形态 | 边界 | `Outcome<Vec<u8>>` / `Outcome<Config>`（具名）/ `Option<Vec<String>>` 三种返回值 ⇒ 草稿分别落 `outcome` 内容位的 `array` + `items` / 本地 `$ref` / `array` + `items`（`Optional` 是粗投影、不落可空轴），三者全过写闸 | 参数化 |
| def_shape(): 六形状 | 正常 | 真透传 fixture（子元素 + 其 schema 文件，经 `reexport_def` / `mirrored_schema_text` 组装，条目带 `description` 注记）替代本地 alias：`reexport = 1`（注记不改变归类）与 `class = 2` / `enum = 1` / `object = 2` / `scalar = 1` / `variant = 1` 计数逐字不变（既有用例 `render_all的def_shape六形状` 的 fixture 换真透传、断言逐字保留） | 表驱动 |
| load_contracts(): 本地 alias 停摆 | 异常 | `$defs` 含 `{"$ref": "#/$defs/Alpha"}` ⇒ `Err` 且点名本地别名；零生成物、零半真报告 | 单例 |
| render_all(): 幂等与三生成物 | 正常 | 既有「三生成物齐备 / 幂等 / 分类不借判据分类」断言逐字保留（本变更零新渲染分支） | 单例 |
| is_fqn(): 契约面零回归 | 正常 | `crate::is_fqn("App.Core.Export")` 为真、`crate::is_identifier("file_stem")` 为真；crate 根五名在册形态不变（接口面两 op 零 delta） | 参数化 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| （无） | 零 mock：`TempDir` 真实落盘（模型 toml / 入口源文件 / schema + md）并真实读盘；`bootstrap` 的取数面走真实 `extract` | 闭环与渲染用例 |
| `common.json`（映射规则表） | 不替换：`meta()` 是 `include_str!` 编译期纯函数 ⇒ 闭环反例用「草稿文本替换成表外键」表达，MUST NOT 引入可注入的规则表替身 | 闭环正 / 反例 |
| 子元素契约（透传目标） | 真实文件（`write_pair_schema` + `reexport_def` 夹具），不是 mock | `def_shape` 真透传 fixture |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs

`assets.interface` 的三数组二分改读同一谓词：`$ref` + 注记的条目从此归 `reexports`（`types` 面零），三数组语义与 `abstract` 形态逐字不变。

#### 待测功能

- interface_asset(): `assets.interface` 的 `ops` / `types` / `reexports` 二分改读同一透传谓词

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| interface_asset(): 注记 + `$ref` | 正常 | schema 含 `{"$ref": "<子元素>.schema.json#/$defs/Y", "description": …}` ⇒ `types` 零、`reexports` 含 `Y`、`abstract` 报透传（本模块无本地定义） | 单例 |
| interface_asset(): 五注记逐个 | 正常 | `description` / `$comment` / `title` / `examples` / `x-common` 逐个与 `$ref` 并存 ⇒ 仍归 `reexports` | 参数化 |
| interface_asset(): 既有语料零回归 | 边界 | 纯 `$ref` 条目、本地定义条目、`ops` 三面二分逐字不变；坏 JSON 不 `Err`（D-9 既有口径） | 表驱动 |
| interface_asset(): 空面与退化 | 边界 | `$defs` 空 / 缺席 / 条目为标量或数组 ⇒ 三数组空、`abstract` 四形态与字段形状逐字不变 | 参数化 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| （无） | 零 mock：`TempDir` 真实落模型 toml 与 `<叶段>.schema.json`，`interface_asset` 真实读盘；断言面直读 `ArchiModuleDetail.assets.interface` | 全部用例 |
| 模型元素表 | 真实 `crate::dto::elements_of` 装配（不 mock），与本变更零交互 | 全部用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/emit/mod_test.rs

渲染分流的两张表的过滤条件改读同一谓词（MUST NOT 留第二份 `contains_key("$ref")`）；返回形与既有语料产物逐字不变。

#### 待测功能

- local_defs(): 过滤改读同一谓词（非对象条目仍按本地定义放行）
- reexport_defs(): 过滤改读同一谓词，返回形（名字 → `$ref` 原文）不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| reexport_defs(): 注记 + `$ref` | 正常 | 透传条目带注记 ⇒ 只进透传段（读 `render_target` 产出文本），本地定义段零出现；返回的名字 → `$ref` 原文逐字不变 | 单例 |
| local_defs(): 退化输入 | 边界 | `$defs` 缺席 / 空表 / 条目为标量或数组 / `$ref` 值为非字符串 ⇒ 零 panic、返回形不变 | 参数化 |
| local_defs(): 结构键形态 | 边界 | `$ref` + 结构键（装载期已拒的形态）直调渲染 ⇒ 不产本地定义文本（`type_block` 早返回保留，MUST NOT 删） | 单例 |
| reexport_defs(): 既有语料零回归 | 正常 | 纯 `$ref` 与本地定义的分流逐字不变；`render_target` 既有断言（键集 / 泛型 / 空契约 / 载元单点）零改 | 表驱动 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| （无） | 零 mock：`Contract` / schema 由 `json!` 与既有夹具构造，`common` 取真实 `meta()` | 全部用例 |
| 渲染目标表（`EmitTarget.modules`） | 真实 `BTreeMap` 值（由 `ModuleRef` 字面量构造），不是替身类型 | 透传分流用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust_test.rs

渲染逻辑**零改动**：`type_block` 的「含 `$ref` 早返回」保留不删（不再承担判据），组合 / 约束关键字零分支（闸挡在装载期）。

#### 待测功能

- type_block(): 含 `$ref` 早返回保留（稳健性，做直连渲染的测试通路）
- type_block(): 透传条目零本地定义文本（`$ref` + 注记同样零文本）
- type_block(): 组合与约束关键字零渲染分支（不兜底、零字面量）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| type_block(): 早返回 | 边界 | 直调 `type_block` 对 `{"$ref": …}` 条目 ⇒ 空文本；源码锚：该早返回仍在 `type_block` 体内（AC7 第二半，MUST NOT 删；既有辅助 `function_body(source, "fn type_block(")` 取函数体） | 组合 |
| type_block(): 注记 + `$ref` | 正常 | `$ref` + 五注记逐个 ⇒ 仍零本地定义文本（注记不改变透传归类） | 参数化 |
| type_block(): 组合关键字零分支 | 边界 | 直调渲染 `{"allOf": […]}` / `{"patternProperties": {}}` 条目 ⇒ 按兜底 object 形态出无字段 struct、零报错、零专属分支；源码锚：`"allOf"` / `"patternProperties"` / `"if"` / `"then"` / `"pattern"` / `"unevaluatedProperties"` 零字面量 | 参数化 |
| type_block(): 既有语料零回归 | 正常 | 六形状与「可空 / 可选 / 纯 null」九组语料逐字不变（直调渲染器，不过写闸） | 表驱动 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| （无） | 零 mock：`Contract` / schema 由 `json!` 构造，`common` 取真实 `meta()`；`DefsView` 由真实 schema / 空查表装配 | 全部用例 |
| 源码文本 | `include_str!("rust.rs")` —— 真实文件文本 | 早返回与零字面量锚 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts_test.rs

同上一节，TS 侧对称：`type_block` 早返回保留、组合与约束关键字零分支。

#### 待测功能

- type_block(): 含 `$ref` 早返回保留（稳健性，做直连渲染的测试通路）
- type_block(): 透传条目零本地定义文本（`$ref` + 注记同样零文本）
- type_block(): 组合与约束关键字零渲染分支（不兜底、零字面量）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| type_block(): 早返回 | 边界 | 直调 `type_block` 对 `{"$ref": …}` 条目 ⇒ 空文本；源码锚：该早返回仍在 `type_block` 体内（AC7 第二半，MUST NOT 删） | 组合 |
| type_block(): 注记 + `$ref` | 正常 | `$ref` + 五注记逐个 ⇒ 仍零本地定义文本 | 参数化 |
| type_block(): 组合关键字零分支 | 边界 | 直调渲染 `{"allOf": […]}` / `{"if": …}` 条目 ⇒ 兜底形态、零报错、零专属分支；源码锚：六关键字零字面量 | 参数化 |
| type_block(): 既有语料零回归 | 正常 | 七种协议映射语料与 `interface_block` / 字面量联合语料逐字不变（直调渲染器，不过写闸） | 表驱动 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| （无） | 零 mock：schema 由 `json!` 构造，`common` 取真实 `meta()`（`interface_block` / `value_type` 读真实规则表） | 全部用例 |
| 源码文本 | `include_str!("ts.rs")` —— 真实文件文本 | 早返回与零字面量锚 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs

契约面第二个 op `is_fqn` 的承载处：本变更零改动，只为契约面覆盖与 AC9 的「两 op 零 delta」留回归锚。

#### 待测功能

- is_fqn(): 契约面 op——元素 FQN 形态判据（合法 / 非法边界零回归）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| is_fqn(): 形态边界 | 边界 | 合法（四段 / 单段 / 千字符超长）与非法（`""` / 含 `/` / 含 `\` / 盘符前缀 / 空段 `A..B` / 带点段）逐值（既有用例 `link复用同一判据` 的五形态逐字保留并补超长臂） | 参数化 |
| is_fqn(): 契约面零 delta | 正常 | 合法 / 非法边界的既有断言零改（判据体零改动）；等价于「契约面两 op 行为零回归」，零具名类型（`$defs` 为空）不产生类型面用例 | 单例 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| （无） | 零 mock：判据是纯字符串函数，直接给入参 | 全部用例 |

## 不可测试项

所有实现文件均有可解析的测试路径；下表是**没有单元测试面**的验收事实（不是模块缺失），逐项给出原因与承接处：

| 项 | 原因 | 承接处 |
|---|---|---|
| 1 · `packages/desktop/package.json` 的 `version` 0.7.36 → 0.7.37（AC10） | 版本行是发布纪律事实（`AGENT.md`），crate 内无任何消费者读它，仓库也无既有版本断言；为一个常量新增断言会引入与判据无关的测试基础设施 | acceptance 阶段按 AC10 核对 diff：`version` 恰为 0.7.37、`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随且文件零改动、`src-tauri/Cargo.toml` 逐字不变 |
| 2 · 生成物与 bindings 的逐字节不变（AC5 后半 / AC10） | 需真实执行 `pnpm api:export` / `api:check` / `bindings:export` 并比对工作区字节，属命令级事实；单元测试面只能覆盖判据本体（存量 14 份 schema 过闸，见 `schema_test.rs` 的存量零回归） | acceptance 阶段实跑三条命令并比对 diff（`INDEX.toml` / 全部 `.i.*` / `src/types/generated/**`） |
| 3 · `apiFindings` 读数（35 条 `docMissing`）与 `archi_api check` 的 `mismatched` / `orphaned` / `missing` 三列全空（AC6 后半） | 读数是真实工作区 + CLI 的产物，不是函数返回值可单测的形态 | acceptance 阶段实跑 `archi_drift` / `archi_api check` 并逐字比对基线读数 |
| 4 · `.dev-team/architecture/models/Backend/Core/Archi.md` 的「只增一条不变量、零导出名、零判据长表」（AC9） | 文档无结构，机器可判的只有 diff 形态；`read` 之外的自动化断言会把「理由文本」变成第二份判据 | 资产已在盘（17277 B）；acceptance 阶段按 diff 核对（R-9：裁哪条子闸就同批回退对应句子） |
| 5 · `.dev-team/architecture/models/Backend/Core/Archi.schema.json` 逐字节不变（AC9 前半） | 字节不变是 diff 事实；可单测的等价事实只有「两 op 行为零回归 + 零具名类型」 | 等价事实由 `contract_test.rs`（`is_identifier`）与 `paths_test.rs`（`is_fqn`）承接；字节面 acceptance 阶段按 `git diff` 核对 |
| 6 · spec delta 的已知静默清单 L1 四行 + L2 三行（AC9 后半） | 规格文本事实，不参与编译、无代码消费者 | 归档评审时逐项对照实现里仍然静默的形态 |
| 7 · `openspec/specs/**` 基线零改动与 delta 形态（AC10） | 仓库级改动集事实 | acceptance 阶段 `git status --porcelain` 核对；delta 形态（MODIFIED 整段拷贝后改、每条 `### Requirement` 至少一个 `#### Scenario:`）在归档评审时逐条比对 |
