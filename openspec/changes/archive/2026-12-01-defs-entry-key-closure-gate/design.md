# 设计: defs-entry-key-closure-gate

> **变更**: `defs-entry-key-closure-gate`（`$defs` 条目层与值位的键集封闭：四子闸 / 四张封闭集 / 已知静默清单）
> **输入**: 本目录 `proposal.md`（定稿）、`explore.md`（§0–§10）、`specs/desktop-archi-api/spec.md`（ADDED ×1 + MODIFIED ×6）、`specs/desktop-archi-api-check/spec.md`（ADDED ×1 + Module Contract 增量 ×1）
> **性质**: 装载期闸的一次原子交付——把「写了却没有」从静默改成写闸错误。**闸数仍九道**：G1 / E / G2 / G4 落 ⑨ 的 `$defs` / 值位校验内，G3 是既有 ②（`$ref` 形态与兄弟键）的**改写**（落点不变）。**零新元素、零新关系、零新导出、零生成物 diff**。
> **模型面**: **零 delta**——不调用 `archi_element` / `archi_relation`。落笔前实测 `archi_drift`：`status = clean`、`passed = true`、54 元素 / 127 关系、`apiFindings` 35 条全 `docMissing`、`modelHash = sha256:16b697f634bca93a9906398d9d1eceba018e8e007e84fd524d338226812e210d`——本变更不改变这五项读数。`Backend.Core.Archi.schema.json` 逐字节不变（仍两 op / 零类型），`graph/model/*.toml` 逐字节不变。
> **契约资产实况**: `.dev-team/architecture/models/Backend/Core/Archi.md` 的「不变量 · 契约面」键集封闭条目**已在工作树落地**（`git diff` 可见、只增一条、零导出名）；本相位只做核对，不重复落笔。

本设计遵守三资产分工：**TOML 答拓扑、schema 答接触面、md 答理由**。拓扑零 delta，故落笔顺序退化为：接触面（键集与值域的判据面 C1–C5 + 渲染分流 C6）→ 理由（C7 核对）→ 版本与改动集（C8）。四子闸的语义、四张集的内容、判序与债表已在 delta spec 定稿；本设计只定**实现口径**（持有处、函数形状、首命中顺序、文案族、以及 spec 留给 dev-design 的常量命名与集持有形态）。

---

## 架构组件 (Architecture Components)

### C1 · 契约谓词与注记切片（`core/archi/src/api/contract.rs`）

- **职责**：持有一份**注记集切片**与**两个谓词**——`is_annotation_key`（注记键判据，唯一读取切片的地方）与 `is_reexport_entry`（透传条目判据 = 含 `$ref` ∧ 其余键 ⊆ 注记集）。三资产面（写闸 / 判据 / 生成）的「这条 `$defs` 条目是透传还是本地定义」从此只有一个真值来源。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/api/contract.rs`。
- **依赖**：`serde_json::Value`（已有）；`schema` / `check` / `emit` / `api::mod` / `dto` 五处**已**指向本模块（`schema.rs` 顶部已 `use super::contract::{self, Contract}`）⇒ **零新增依赖边**。
- **技术**：
  - `pub(crate) const ANNOTATION_KEYS: [&str; 5] = ["description", "$comment", "title", "examples", "x-common"];`（**全仓唯一定义**；`schema.rs` 经 `use super::contract::ANNOTATION_KEYS` 读它，MUST NOT 另抄一份字面量）。
  - `pub(crate) fn is_annotation_key(key: &str) -> bool`——`ANNOTATION_KEYS.contains(&key)`。它是切片的**唯一读者**：透传谓词与 `schema` 的两处兄弟键判据、两张允许集的注记子集都经它。
  - `pub(crate) fn is_reexport_entry(definition: &Value) -> bool`——`as_object()` 后 `contains_key("$ref")` ∧ 每个键 `== "$ref"` 或 `is_annotation_key(键)`；非对象 ⇒ `false`（与 `local_defs` 的 `unwrap_or(true)` 口径相容）。**值类型不参与判定**（`{"$ref": null}` 仍是透传条目——名字合法性归写闸，谓词只答分类）。
  - `Contract::from_schema` 的 `types` / `reexports` 二分改读 `is_reexport_entry`；`reexports` 的第二道门槛（`reexport_target` 能反查出外部目标 FQN）**逐字不变**——本地 `$ref` 因此既不进 `types` 也不进 `reexports`（既有行为，零变化）。
  - `Contract` 的两个字段注释改准：`types` = 本模块自有定义（**非透传条目**）、`reexports` = 透传条目且目标可反查。`ContractOp` / `verify` / 七族名字闸 / 落点闸 / 预留名闸**逐字不变**。
- **为什么在这一层**：spec 的 Module Contract 把「注记集切片 + 透传谓词」的持有处记为落点建议 `contract.rs`；该文件是 `api` 内被五处依赖的中枢，放这里既零新增依赖边，又让「协议词汇单点持有」与既有 `X_FUNCTION` / `X_CONSTRUCTOR` / `X_STATIC` 三个常量的纪律同形。

### C2 · 装载期四子闸（`core/archi/src/api/schema.rs`）

- **职责**：在既有九道闸的 ⑨ 内实现 G1 / E / G2 / G4 与 G3 改写，并持有两张允许集的**结构键部分**、两张 `type` 值域集、值位族错位专属文案的键集。`validate_schema` 的签名与闸条数**不变**。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs`。
- **依赖**：`super::{meta, protocol_key}`（值位允许集的映射规则键派生：`meta()` 是 `include_str!` 纯函数，零读盘）、`super::contract::{ANNOTATION_KEYS, is_annotation_key}`（C1）。
- **技术**：

  | 常量 | 内容 | 用途 |
  |---|---|---|
  | `ENTRY_STRUCTURAL_KEYS` | 14 键：`$ref` / `type` / `properties` / `required` / `oneOf` / `anyOf` / `default` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-class` / `x-constructor` / `x-static` | 条目层允许集的**结构键**部分；允许集判定 = 本集 ∪ `is_annotation_key` ⇒ **结构性消除注记双写**（spec 的 19 键表 = 14 + 5） |
  | `ENTRY_TYPE_VALUES` | `object` / `string` / `integer` / `number` / `boolean` | E 的值域（缺省合法） |
  | `VALUE_STRUCTURAL_KEYS` | 14 键：`$ref` / `type` / `properties` / `required` / `items` / `additionalProperties` / `oneOf` / `anyOf` / `const` / `default` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` | 值位允许集的结构键部分（+ 注记切片 + 映射规则键 = spec 的 19 键 + 动态） |
  | `VALUE_TYPE_VALUES` | 上述五值 + `array` + `null` | 值位 `type` 值域（数组形态另判，见数据模型） |
  | `VALUE_ONLY_KEYS` | `items` / `additionalProperties` | **只喂文案**：条目层命中它们时报「条目层没有落点」，MUST NOT 落通用未知键族 |
  | `COMPOSITION_KEYS` / `CONSTRAINT_KEYS` | 构图族 16 词 / 约束族 10 词（逐字取 spec 的两族清单） | **只喂文案**（族别归因），MUST NOT 参与判定——判定是 allowlist，表外键即使不在两族内也照样被拒 |

  - **判据形状（私有函数）**：`verify_entry_keys`（E → G1 → G4）与 `verify_value_positions`（R2–R5 枚举根 → `visit_value` 递归）在逐条目循环末尾调用；`verify_module_value_positions`（R1）在循环之后、`verify_class_key_positions` 之前调一次。
  - **`visit_value` 的四个下行口**：`properties.<f>` / `items`（值为对象时）/ `additionalProperties`（值为对象时）/ `oneOf`·`anyOf[i]`。**MUST NOT 纯递归**：`examples` 是任意 JSON 数组、`default` 是标量、`x-function` 内层是自由形状（裁决 C）——纯递归会把 `params[].name` 判成未知键、把 `examples` 的元素当 schema 扫。
  - **映射规则键派生**：`verify_defs` 每趟调一次 `meta()`，把 `meta().common.keys()` 逐个经 `super::protocol_key` 归一成 `Vec<String>` 往下传（现网恰 `outcome`）；MUST NOT 手抄规则名，MUST NOT 为此改 `validate_schema` 签名（`meta()` 零入参、纯函数）。
  - **`$ref` 分支（G3 / B1）**：既有六项黑名单换成「兄弟键 ⊆ 注记集」，并在同一分支开头判死本地 `$ref`（`is_top_level_ref` 命中即 `ApiError`）。
  - **doc 同步**：`validate_schema` 的九闸 doc 块的 ⑨ 与 `verify_defs` 头注释补四子闸一句（**保留** `骨架判据` / `两键形态` / `落点` 三个既有 needle，`schema_test::schema闸九别名与doc随动` 才不红）。
  - **逐字不变**：`DEGRADED_KINDS` / `degraded_marks` / `build_index` / `verify_class_members` / `verify_class_key_positions` / `verify_identity` / `verify_keyspace` / `verify_shape` / `verify_mirror` / `verify_ref_prefix` / `verify_top_level_keys` / `verify_closed_vocabulary` / `ApiFormStatus` / `IndexEntry`。

### C3 · 判据面（`core/archi/src/api/check.rs`）

- **职责**：`apiMissing` 的类型面改读 C1 的透传谓词——`$ref` + 注记的条目从此不进 `declared_types`，不再要求代码里有它。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/api/check.rs`。
- **依赖**：`super::contract::is_reexport_entry`（C1）。
- **技术**：删除 `pub(crate) fn is_pure_ref_alias`（判据体 `contains_key("$ref") && len() == 1` 一并退役）；`declared_types` 的过滤条件改为 `!contract::is_reexport_entry(definition)`。`missing_contracts` 的其余面（构造器双向排除、签名归一致性、`line = 0` 口径）、两支首错序、`category_of`、`severity()`、`ArchiApiFindingKind::ALL` 长度、`gating_findings` / `passed` 推导**逐字不变**（零新 kind、零新档位）。
- **零新增判据**：坏 `$ref` 形态在装载期死，判据面结构上收不到——MUST NOT 为它们产出半真 `apiFindings`。

### C4 · 渲染分流与索引类目（`core/archi/src/api/emit/mod.rs` / `core/archi/src/api/mod.rs`）

- **职责**：把「哪些 `$defs` 条目进本地定义段、哪些进透传段、`INDEX.toml` 的 `reexport` 类目怎么记」收敛到同一谓词。
- **文件**：`.../api/emit/mod.rs`、`.../api/mod.rs`。
- **技术**：
  - `emit::reexport_defs`：过滤条件由「`get("$ref")` 有话」改为 `contract::is_reexport_entry`（名字 → `$ref` 原文的返回形不变）。
  - `emit::local_defs`：过滤条件由「不含 `$ref`」改为 `!contract::is_reexport_entry`（非对象条目仍按本地定义放行——`unwrap_or(true)` 的既有口径兼容）。
  - `api::def_shape`：`$ref` 支由 `contains_key("$ref")` 改为 `contract::is_reexport_entry`，`reexport` 类目语义与判序（`$ref` → `x-class` → union → 标量 → object）**逐字不变**。
  - `notice_lines` / `declared_ops` / `warn_missing_x_class` / `reject_generics` / `index_entries` / `categories_of` / `render_all` / `bootstrap` / `load_contracts` / `enabled` **逐字不变**；`INDEX.toml` 的 `categories` 键集合与计数口径不变。
- **注意**：`warn_missing_x_class` 经 `local_defs` 间接受益（透传条目本就不会被它扫）——零代码改动。

### C5 · 投影二分（`core/archi/src/dto.rs`）

- **职责**：`archi_module` 的 `assets.interface` 三数组二分改读同一谓词（`$ref` + 注记的条目归 `reexports`）。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/dto.rs`。
- **技术**：`interface_asset` 内的 `crate::api::check::is_pure_ref_alias` 调用换成 `crate::api::contract::is_reexport_entry`；`ops` / `types` / `reexports` 三数组语义、`ArchiInterfaceAsset` 的字段形状、`abstract` 六形态、坏 JSON 不 `Err` 的既有口径（D-9）**逐字不变**，只改字段注释里的「纯 `$ref` alias」措辞为「透传条目」。

### C6 · 渲染器（`core/archi/src/api/emit/rust.rs` / `emit/ts.rs`）

- **职责**：**零逻辑改动**。两处「含 `$ref` 早返回」保留不删（直连渲染的测试路径仍可达），注释改准为「结构上收不到，保留为稳健性」——它们不再承担判据（判据在 C1）。
- **机械判据**：两文件内 `"allOf"` / `"patternProperties"` / `"if"` / `"then"` / `"pattern"` / `"unevaluatedProperties"` **零字面量**（当前实测已是零，本变更 MUST NOT 引入任何一条）；组合 / 约束关键字零渲染分支 = 「闸挡在装载期、渲染期不兜底」的源码自证。

### C7 · 契约资产理由（`.dev-team/architecture/models/Backend/Core/Archi.md`）

- **职责**：在「不变量 · 契约面」承载键集封闭的**理由**（为什么是允许集而不是黑名单、为什么两层 `type` 值域不对称、允许但无产物的形态登记在哪）。
- **实况**：该条目已在工作树落地（6 行，`git diff` 可见），零导出名、零判据长表，符合 AC9。
- **落笔纪律**：本相位**只核对不新增**；若实现裁剪任一条子闸（例如 G4 或 E 不做），MUST 同批回退对应句子（R-9），MUST NOT 先写「已封闭」再留例外。同目录 `.schema.json` 零改动（本变更加的是内部闸，不是导出）。

### C8 · 版本与改动集边界

- **职责**：`packages/desktop/package.json` 的 `version` 0.7.36 → 0.7.37（patch +1）；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随、**文件本身零改动**；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动（`meta.tool_version` 取 `CARGO_PKG_VERSION`，动了会让全部生成物头注释 diff）。
- **三条命令串**（`api:export` / `api:check` / `check`）逐字不变。

---

## 变更清单 (Change Inventory)

<!-- 新增文件：本变更新增 0 个文件——所有改动落在既有实现 / 文档文件内；四张集与两个谓词分别挂在既有的 `api/schema.rs` 与 `api/contract.rs`。 -->

### 修改文件

| 文件 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/core/archi/src/api/contract.rs` | 新增 `pub(crate) const ANNOTATION_KEYS: [&str; 5]`、`pub(crate) fn is_annotation_key(key: &str) -> bool`、`pub(crate) fn is_reexport_entry(definition: &Value) -> bool`；`Contract::from_schema` 的 `types` / `reexports` 二分改读 `is_reexport_entry`；`Contract` 两字段注释改准（「非透传条目」/「透传条目且目标可反查」） | C1；`verify` / `ContractOp` / `duplicate_keys` / 七族名字闸 / 落点闸 / 预留名闸逐字不变 |
| `.../api/schema.rs` | 新增七常量（`ENTRY_STRUCTURAL_KEYS` / `ENTRY_TYPE_VALUES` / `VALUE_STRUCTURAL_KEYS` / `VALUE_TYPE_VALUES` / `VALUE_ONLY_KEYS` / `COMPOSITION_KEYS` / `CONSTRAINT_KEYS`）；`verify_defs` 的 `$ref` 分支改写为「本地 `$ref` 判死 + 兄弟键 ⊆ 注记集」；逐条目末尾新增 `verify_entry_keys`（E → G1 → G4）与 `verify_value_positions`（R2–R5 → `visit_value`）；循环后新增 `verify_module_value_positions`（R1）；新增私有 `visit_value` / `verify_entry_type` / `verify_entry_key_set` / `verify_union_exclusivity` / `verify_value_type` / `visit_function_value_roots` / `is_allowed_entry_key` / `is_allowed_value_key` / `key_family` / `entry_allowlist` / `value_allowlist` / `protocol_value_keys`；`validate_schema` 九闸 doc 与 `verify_defs` 头注释同步 | C2；`validate_schema` 签名与闸条数不变；`DEGRADED_KINDS` / `degraded_marks` / `build_index` / `verify_class_members` / `verify_class_key_positions` / `verify_closed_vocabulary` 逐字不变 |
| `.../api/check.rs` | 删除 `pub(crate) fn is_pure_ref_alias`；`declared_types` 改读 `contract::is_reexport_entry`；`declared_types` / 文件头 doc 的「纯 `$ref` alias」措辞改准为「透传条目」 | C3；`missing_contracts` 其余面、两支首错序、`category_of`、`severity()`、`ALL` 长度逐字不变 |
| `.../api/emit/mod.rs` | `local_defs` / `reexport_defs` 改读 `contract::is_reexport_entry`（MUST NOT 留第二份 `contains_key("$ref")` 判据） | C4；`notice_lines` / `declared_ops` / `warn_missing_x_class` / `reject_generics` / `render_target` 逐字不变 |
| `.../api/mod.rs` | `def_shape` 的 `$ref` 支改读 `contract::is_reexport_entry`（`reexport` 类目语义不变）；`def_shape` doc 的「纯 `$ref`」措辞改准 | C4；`index_entries` / `categories_of` / `render_all` / `bootstrap` / `load_contracts` / `enabled` / `reexport_target` / `protocol_key` 逐字不变 |
| `.../dto.rs` | `interface_asset` 的二分改读 `crate::api::contract::is_reexport_entry`；`ArchiInterfaceAsset` 字段注释措辞改准 | C5；零字段 / 零语义 / 零 specta 出线变化 |
| `.../api/emit/rust.rs` | **零逻辑改动**：`type_block` 的「含 `$ref` 早返回」注释改准为「结构上收不到，保留为稳健性」 | C6；MUST NOT 新增任何组合 / 约束关键字分支 |
| `.../api/emit/ts.rs` | 同上（`type_block` 早返回注释改准） | C6 |
| `packages/desktop/package.json` | `version` 0.7.36 → 0.7.37 | C8；三条命令串逐字不变 |

### 契约资产（理由文档）

| 文件 | 具体修改 | 说明 |
|---|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 「不变量 · 契约面」键集封闭条目——**已在工作树**；本相位核对「只增一条、零导出名、零判据长表」 | C7 / AC9；MUST NOT 列任何导出名（导出名归同目录 `.schema.json`） |

### 零改动面（核对结论）

| 对象 | 理由 |
|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | 本元素的公开面仍是两个纯标量 op（`is_identifier` / `is_fqn`）与空 `$defs`；本变更加的是内部闸，不是导出 |
| `.dev-team/architecture/graph/model/*.toml`、`graph/INDEX.toml` | 拓扑零 delta：零新元素 / 零新关系 / 零字段变化 |
| `.../api/emit/{rust,ts}.rs` 的渲染逻辑 | MUST NOT 为组合关键字补渲染（那是「加继承」，属姊妹篇 `x-class-inheritance-support`）、MUST NOT 为本地 alias 补渲染（B2 同属姊妹篇裁决面）、MUST NOT 在渲染期兜底任何被闸拒的形态 |
| `crates/infra/agent/src/archi-knowledge.md` + `archi_knowledge_test.rs` | 体量锚余量仅 8 B / 19 B（骨架 1823→门限 1831、全文 2012→门限 2031）⇒ 键集封闭与已知静默清单只落 spec（提案 D9），MUST NOT 抬锚 |
| `.../drift/report.rs`、判据词汇面 | `ArchiApiFindingKind::ALL` 十值、`severity()` 三档、`category` 七值、`REPORT_VERSION = 3` 逐字不变（本变更零新判据） |
| `.../api/common.json` | 映射规则表；摘要进全部生成物头注释 ⇒ 改它即全量重生成。值位允许集的协议键**派生**自它（零第二份清单） |
| `.../api/extract/**`、`.../api/paths.rs` | 逻辑类型词汇与路径派生零改动（R1–R5 只读 schema 值，不经类型投影） |
| `.dev-team/architecture/models/**/*.schema.json`（13 份）与 `archi/tests/corpus/**` | 接口面零改动；实测每条目键集 / 值位键集 / 两层 `type` 逐项 ⊆ 允许集（见数据模型「存量实测」） |
| `crates/infra/agent/src/sdk/tools.rs` 的写闸 | 已调 `archi::validate_schema` 同一函数 ⇒ 四子闸自动生效，本层零改动 |
| `packages/desktop/src-tauri/Cargo.toml` / `src-tauri/tauri.conf.json` | 版本纪律：crate 版本行与 `tauri.conf.json` 均不随动 |
| `.dev-team/architecture/graph/INDEX.toml` / 全部 `.i.*` / `packages/desktop/src/types/generated/**` | 生成物与 bindings 零手改、零字节变化（`api:export` / `bindings:export` 幂等） |
| `openspec/specs/**` 基线 | delta-only：本 change 只在自己的 `specs/` 下写 delta，归档时才并入基线 |

### 测试文件（影响登记；新增用例由测试相位承接）

| 文件 | 影响等级 | 登记内容 |
|---|---|---|
| `.../api/schema_test.rs` | **会变红 → 必须改判** | ① `verify_defs的ref只能指顶层` 的第二段把 `#/$defs/A` 判为 `Ok`，B1 后它必须 `Err`（保留外部形态那一条 `Ok` 臂）；② `verify_defs同类型只定义一次` 用 `{"B": {"$ref": "#/$defs/A"}, "C": …}` 作正例，B1 后同样必须改判（多引用一次定义改成经 `properties` 镜像或外部透传表达）；③ `verify_defs空与边缘形态` 的「标准关键字（`anyOf` / `minLength` / `pattern`）⇒ `Ok`」翻成 `minLength` / `pattern` 各 `Err`、`anyOf` 仍 `Ok`；④ `schema闸九别名与doc随动` 的三个 needle（`骨架判据` / `两键形态` / `落点`）在 doc 同步后仍须命中（实现 MUST 保留它们）。新增六组语料（正例 / 反例逐键 / 值位族错位 / 值位封闭 / 互不遮蔽 / 源码自证）与存量 13 份 + corpus 的 fixture 驱动归测试相位 |
| `.../api/check_test.rs` | **会变红 → 必须改判** | ① `纯alias判据单一` 的六形态边界按新判据重写（`$ref` + `description` / `title` / `examples` / `$comment` / `x-common` 由 `false` 翻 `true`；`$ref` + `x-class` 等结构键仍 `false`）；② `三消费者一份判据` 的计数锚（定义 1 + 调用 3 = 4）按新事实**重算**为「定义 1 处（`contract.rs`）+ 六消费面各 1 处调用」，MUST NOT 放宽计数或删断言；用例名与 doc 里的 `is_pure_ref_alias` 措辞同批改准 |
| `.../api/contract_test.rs` | 零断言改判（核对项） | `透传与类型按纯alias二分` 的本地 alias 臂经 `reexport_target` 反查失败仍不入两表 ⇒ 行为逐字不变；用例名措辞随谓词更名可改 |
| `.../api/mod_test.rs` | **会变红 → 必须改判** | `render_all的def_shape六形状` 的 `"Reexport": {"$ref": "#/$defs/Alpha"}` 是本地 alias，B1 后 `load_contracts` 直接 `Err` ⇒ 该 fixture 必须换成**真透传**（补一个子元素 + 其 schema 文件，经既有 `reexport_def` / `mirrored_schema_text` 夹具形态），`reexport = 1` 计数不变。bootstrap 闭环用例（`Outcome` 返回的草稿原样过 `validate_schema`）归测试相位 |
| `.../dto_test.rs` | 零断言改判（核对项） | 既有语料的透传条目全是外部 `$ref` ⇒ 二分结果逐字不变；「`$ref` + `description` 归 `reexports`」正例归测试相位 |
| `.../api/emit/mod_test.rs` / `rust_test.rs` / `ts_test.rs` | 零断言改判 | 三处直接调渲染器，不过写闸；语料里的值位 `$ref` 不受影响。`emit/{rust,ts}.rs` 的组合关键字零字面量自证归测试相位 |

### 公共函数 / API

crate 级导出（`pub`，跨 crate 可见面）：

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `Contract::from_schema` | `.../api/contract.rs` | 修改（内部二分） | `pub fn from_schema(fqn: &str, file: &str, schema: &Value) -> Contract` | 签名与失败面（零 `Result`）不变；`types` / `reexports` 二分改读 `is_reexport_entry` |
| `schema::verify_defs` | `.../api/schema.rs` | 修改（行为） | `pub fn verify_defs(schema: &Value) -> Result<(), ApiError>` | 签名不变；`$ref` 分支改写（G3 / B1）+ 逐条目末尾 E / G1 / G2 / G4 + 循环后 R1。闸数仍九道 |
| `schema::validate_schema` | `.../api/schema.rs` | 修改（仅 doc + 行为随 ⑨） | `pub fn validate_schema(fqn: &str, text: &str) -> Result<Contract, ApiError>` | **签名零改动**：写闸与装载期仍是同一函数（四子闸经它自动生效） |

crate 内导出（`pub(crate)`；不算公共 API，但它们是本变更契约单点的落点，签名在此钉死）：

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `contract::is_reexport_entry` | `.../api/contract.rs` | **新增** | `pub(crate) fn is_reexport_entry(definition: &Value) -> bool` | 透传条目的**唯一**判据：含 `$ref` ∧ 其余键 ⊆ 注记集；六消费面共用（AC7 的计数口径：定义 1 处 + 调用 6 处），MUST NOT 在别处再写一份 |
| `contract::is_annotation_key` | `.../api/contract.rs` | **新增** | `pub(crate) fn is_annotation_key(key: &str) -> bool` | 注记集切片的唯一读取点；透传谓词、两处兄弟键判据、两张允许集的注记子集都经它 |
| `emit::local_defs` | `.../api/emit/mod.rs` | 修改（过滤条件） | `pub(crate) fn local_defs(schema: &Value) -> Vec<(String, Value)>` | 过滤改读 `is_reexport_entry`（非对象条目仍按本地定义放行） |
| `emit::reexport_defs` | `.../api/emit/mod.rs` | 修改（过滤条件） | `pub(crate) fn reexport_defs(schema: &Value) -> Vec<(String, String)>` | 过滤改读 `is_reexport_entry`，返回形（名字 → `$ref` 原文）不变 |
| `check::is_pure_ref_alias` | `.../api/check.rs` | **删除** | — | 语义被 `is_reexport_entry` 取代（「纯」的判据 `len() == 1` 退役）；删除后源码面不再有第二份别名判定 |

> **内部单点（私有，不计入 API 面）**：`schema` 侧 `verify_entry_keys` / `verify_entry_type` / `verify_entry_key_set` / `verify_union_exclusivity` / `verify_value_positions` / `verify_module_value_positions` / `visit_value` / `verify_value_type` / `visit_function_value_roots` / `is_allowed_entry_key` / `is_allowed_value_key` / `key_family` / `entry_allowlist` / `value_allowlist` / `protocol_value_keys`；`check::declared_types`、`api::def_shape`、`dto::interface_asset` 改内部过滤条件，签名不变。
> 驱动面（IPC `archi_api_*` / CLI `archi-api-gen` 三条子命令 / agent 工具 `archi_write` / `archi_edit` / `archi_drift` / `archi_generate`）**签名零改动**：全部经 `validate_schema` 与 `render_all` 间接受益/受限。

<!-- 类型定义：本变更零新增、零修改公共类型——`Contract` / `ContractOp` / `ArchiInterfaceAsset` / `ApiMeta` / `CommonRule` / `IndexEntry` 的字段与出线形状逐字不变，只有字段注释措辞改准；无新 DTO、零 specta 出线。 -->

### 配置

| 配置键 | 所在文件 | 新增/修改 | 值类型 | 默认值 | 说明 |
|---|---|---|---|---|---|
| `version` | `packages/desktop/package.json` | 修改 | `string` | 现值 `0.7.36` | patch +1 → `0.7.37`（`AGENT.md` 版本纪律）；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随（文件零改动），`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动。**零配置键变化**——架构域 `config.json` 的 `ignore` / `exclude`、工作区 `write_protection` 面逐字不变 |

---

## 数据模型 (Data Model)

### 四张封闭集（允许集的正当性 = 逐键点名消费者）

允许集判定 = **结构键集 ∪ 注记切片**（`is_annotation_key`）；值位另有**映射规则键**（`common.json` 规则名经 `protocol_key` 归一，现网恰 `outcome`）。注记切片只定义一处，两张允许集 MUST NOT 各抄一份注记字面量。

| 层 | 结构键（14） | 注记（共享切片 5） | 动态键 |
|---|---|---|---|
| 条目层 `$defs.<T>` | `$ref` / `type` / `properties` / `required` / `oneOf` / `anyOf` / `default` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` / `x-class` / `x-constructor` / `x-static` | `description` / `$comment` / `title` / `examples` / `x-common` | — |
| 值位 | `$ref` / `type` / `properties` / `required` / `items` / `additionalProperties` / `oneOf` / `anyOf` / `const` / `default` / `minimum` / `maximum` / `exclusiveMinimum` / `exclusiveMaximum` | 同上（同一常量） | 映射规则键（`outcome`） |

- **条目层刻意不含 `items` / `additionalProperties`**：`$defs` 条目是**具名类型**，`array` / map 没有具名落点；命中共专属文案（「条目层没有落点」），MUST NOT 落通用未知键族。
- **逐键消费者**：与 spec 的「键 → 消费者」两表逐行对齐（条目层 19 行 + 值位 19 行）。零消费者的键只有两类显式例外：注记（不携带断言），与裁决 A2 保留的值位 `properties` / `required`（协议内合法、产物待补，登记 L1）。

### `type` 值域（两层不对称）

| 层 | 接受 | 拒绝 | 出路 |
|---|---|---|---|
| 条目层 | `object` / `string` / `integer` / `number` / `boolean`，或缺省 | `array` / `null` / 数组形态（`["object","null"]` 一类） | 容器写进值位（字段值 / 参数位）；可空写进值位 |
| 值位 | 上述五值 + `array` + `null`；数组形态 `[X]` / `[X, "null"]` | 数组形态的**非 `null` 项 ≠ 1**（`["string","integer"]` 多类型联合、`["null"]` 零非空项、非字符串项） | 多类型联合：分开写两处（载荷联合的线形态未定义，见 L1）；纯 null：写 `"type": "null"` |

- 数组形态判据（值位）：数组**每项都是字符串** ∧ 每项 ∈ 值位值域 ∧ 非 `null` 项**恰一个**。`["null"]` 判死并指向 `"type": "null"`；`["string","null","null"]` 视为合法（非 `null` 项恰一个，多余 `null` 无新增语义）。
- **只做值域谓词，不推形态**：`shape_of` / `def_shape` 的判序与「形态判定只做一次」的纪律逐字不变。

### 值位根（枚举式，MUST NOT 纯递归）

```
R1 模块 op        properties.<k>.x-function.params[].schema / .returns
R2 条目成员       $defs.<T>.properties.<f>  ← 按形状分流：带 x-function ⇒ 其 params[].schema / .returns 是根
                                             （方法 / 函数指针字段）；否则该值本身是值位 schema（数据字段 / 内联 object）
R3 构造入口       $defs.<T>.x-constructor.x-function.params[].schema
R4 静态方法       $defs.<T>.x-static.<名>.x-function.params[].schema / .returns
R5 union 分支     条目层 oneOf / anyOf 的每个分支（分支走同一 value_type）

visit_value 的下行口（四个）：properties.<f> / items / additionalProperties / oneOf·anyOf[i]
```

- **为什么不能纯递归**：`x-function` 内层是自由形状（裁决 C 明写 MUST NOT 设未知键闸）——纯递归会把 `params[]` 的 `name` / `async` / `owner` 判成未知键；`default` / `examples` 也不是 schema（`examples` 是任意 JSON 数组）。值位根因此**枚举式**给出，`visit_function_value_roots` 是 R1/R2/R3/R4 四个「签名位」的唯一走向（只读 `params[].schema` 与 `returns`，内层其余键零判定）。
- **只有对象形态才下降**：`items` / `additionalProperties` 的值为对象才继续 `visit_value`；布尔 `additionalProperties` 与 tuple 形态 `items` 不下降（见待决问题 Q1）。

### 首命中判序（固定，MUST NOT 调换）

```
逐条目（$defs.<T>，既有顺序在前）：
  ① 嵌套 $defs（既有）
  ② $ref 形态与兄弟键（G3 改写；同分支判死本地 $ref = B1）
  ③ x-class 骨架（既有；additionalProperties 先命中「与类语义互斥」）
  ④ collect_nested_refs（既有，值位 $ref 目标仍走它）
  ⑤ 封闭词表三判（既有）
  ⑥ E  · 条目层 type 值域
  ⑦ G1 · 条目层键集（items / additionalProperties 专属文案 → 其余表外键族别文案）
  ⑧ G4 · 条目层 oneOf/anyOf 并存
  ⑨ G2 · 值位（R2–R5 枚举根 → visit_value；值位内部：type 值域 → 键集（enum 特判）→ $ref 兄弟键 → G4 → 四个下行口）
循环之后：
  ⑩ R1 模块 op 的值位（全文档单趟）
  ⑪ verify_class_key_positions（既有，全文档单趟）
  ⑫ 降级词表（既有，仍在最后）
```

- **两层拒同一键的分工**：`x-class` 条目带 `additionalProperties` 命中 ③（「与类语义互斥」）；非 `x-class` 条目带它才落 ⑦（「条目层无 map 落点」）。两族文案 MUST NOT 合并，但 MUST 指向同一出路（容器写在值位）。

### 真值表（谓词与判据）

| 形态 | `is_reexport_entry` | 写闸 | 归类 |
|---|---|---|---|
| `{"$ref": "<外部>.schema.json#/$defs/Y"}` | `true` | `Ok` | `reexports`（透传） |
| `{"$ref": "<外部>…", "description"/"$comment"/"title"/"examples"/"x-common": …}` | `true` | `Ok` | `reexports`（透传 + 注记） |
| `{"$ref": "<外部>…", "type"/"properties"/"oneOf"/…: …}` | `false`（结构键不在注记集 ⇒ 不构成透传条目） | `Err`（G3：文案并列注记集 + 出路） | 装载期死，不产半真报告 |
| `{"$ref": "#/$defs/A"}`（本地别名） | `true` | `Err`（B1：本地 `$ref` 判死） | 同上 |
| `{"$ref": "#/properties/x"}` / `#/allOf/0` | `true` | `Err`（既有「target MUST 是顶层 `$defs` 条目或外部契约文件」） | 同上 |
| 非对象条目 / 无 `$ref` 条目 | `false` | 非对象先命中「值必须是 JSON 对象」；其余归 G1 / E 判 | `types`（本地定义） |

### 错误面族（文案 = 教学面；每族必带 pointer + 族别 + 一条可执行出路）

| 族 | pointer | 必备内容 | 出路 |
|---|---|---|---|
| G3 兄弟键 | `$defs.<T>` / 值位 pointer | 并列注记集五项、「结构关键字」字样（保留既有措辞）、「携带即沦为重复定义」 | 删掉该键，或去掉 `$ref` 写成完整本地定义 |
| B1 本地别名 | `$defs.<T>.$ref` | 点名 `#/$defs/<名>`、「两渲染器零字节 + 透传段解不出目标」 | 同文件复用直接在各处写 `$ref`；跨元素写 `<相对前缀><叶段>.schema.json#/$defs/<名>` |
| G1 表外键（构图 / 约束） | `$defs.<T>.<key>` | 族别（构图族断言了组合 / 约束族断言了约束，本协议零支持）、条目层允许集全量 | 成员写进 `properties`；容器写在值位 |
| G1 值位族错位 | `$defs.<T>.<key>` | 「条目层没有落点」、`$defs` 条目是具名类型 | 容器写进字段值 / 参数位 |
| E 条目层 `type` | `$defs.<T>.type` | 实际值 + 值域五值 + 「数组与 map 无具名落点、nullable 只属值位」 | 容器写值位；可空写值位 |
| G2 值位键集 | 值位 pointer | 值位允许集（结构键 + 注记 + 映射规则键）、族别 | 同上；`enum` 特判见下 |
| G2 值位 `enum` | `<pointer>.enum` | 退役写法、「逐值语义没有落点」 | `oneOf` + `const`（每值一分支，`description` 承语义） |
| G2 值位 `type` | 值位 pointer | 实际值 + 值域七值 + 数组形态规则 | 多类型拆两处；纯 null 写 `"type": "null"` |
| G4 并存 | `$defs.<T>` / 值位 pointer | 并列两键、「条目层优先 `oneOf`、值位优先 `anyOf`（同一份 schema 两处含义不同）、落后一支整段丢」 | 只留一个 |

- **文件前缀**：沿用 `verify_defs` 的既有口径（pointer 点名 + 出路），不新增文件名前缀——那是既有错误面口径，本变更不动（见待决问题 Q3）。
- **族别常量只喂文案**：`COMPOSITION_KEYS` / `CONSTRAINT_KEYS` 参与「这属于哪一族」的措辞判定，**判定本身是 allowlist**；表外键即使不在两族内也照样被拒（落「未归类」措辞）。新增键 MUST 改 spec 的集表，MUST NOT 只加进族别常量。

### 已知静默清单（债表，**落 spec**，MUST NOT 进 `archi-knowledge.md`）

| 层 | 形态 | 本变更后 |
|---|---|---|
| L1 | 值位内联 object（匿名 struct） | 放行，产物仍 `serde_json::Value` / `Record<string, unknown>`（渲染补齐属后续变更） |
| L1 | 值位 `oneOf` / `anyOf` 无可空分支（多类型联合） | 放行，产物仍兜底 |
| L1 | `x-function` 内层未知键（`param` 抄成 `params`） | 放行（内层自由形状的既有纪律，独立变更） |
| L1 | `x-class` 的「至少一条构造通路」 | 放行（跨元素事实，判定面本期缺席） |
| L2 | `oneOf` 与 `anyOf` 并存 | **本变更关闭**（G4） |
| L2 | `default` / `const` 在其触发形态之外 | 不变（键-形态组合面，收益递减） |
| L2 | `minimum` / `maximum` 不在 `type: "integer"` | 不变（同上） |

### 存量实测（落地前复核读数，零回归的硬闸依据）

扫描面：`.dev-team/architecture/models/**/*.schema.json` 13 份 + `archi/tests/corpus/**` 1 份 = **14 份**。

| 项 | 读数 | 结论 |
|---|---|---|
| `$defs` 条目总数 | 6 | — |
| 条目层键集 | `description`×6 / `oneOf`×2 / `type`×4 / `properties`×4 / `required`×3 / `$comment`×1 | 逐项 ⊆ 允许集 |
| 条目层 `type` | `object`×4 + 缺省×2 | ⊆ `ENTRY_TYPE_VALUES` |
| 值位键集 | `type`×32 / `const`×6 / `description`×20 / `$ref`×4 / `items`×1 / `minimum`×1 / `maximum`×1 | 逐项 ⊆ 值位允许集 |
| 值位 `type` | `string` / `boolean` / `["string","null"]` / `integer` / `array` | ⊆ 值位值域（含数组形态 `[X,"null"]`） |
| 条目层 `additionalProperties` / `type: "array"` / 值位内联 object | 各 0 例 | 裁决 A / A2 / E 对自有语料零回归 |

### 持久化

零。本变更加的是**判据**，不新增字段、不迁移数据、不写盘：`validate_schema` 仍是纯函数（`meta()` 是 `include_str!` 的纯函数，零读盘），写闸仍是「校验通过才落盘、失败零落盘」。

---

## 路由 / API 设计 (Route / API Design)

零命令面变化——本变更的接触面是「接口定义文件的合法写法」，不是一处端点：

| 项 | 变化 | 说明 |
|---|---|---|
| IPC（`archi_api_check` / `archi_write` / `archi_edit` / `archi_drift` / `archi_module`） | 零 | 零新命令、零 DTO 字段、零 `bindings` diff |
| agent 工具（`archi_generate` / `archi_api` 三动作 / `archi_drift` / `archi_module`） | 零签名 | 行为随 `validate_schema` 与 `render_all` 变化；工具描述与相位 prompt 零改动 |
| CLI（`archi-api-gen` 的 `generate` / `--check` / `bootstrap`） | 零 | 三条命令串逐字不变 |
| 写闸行为 | **收紧** | `<archi_models_dir>/**/<叶段>.schema.json` 的候选正文多出四子闸（G3 改写 + G1 / E / G2 / G4 新增）；失败仍 `Err` 零落盘，回执仍追加「接口已校验」 |
| 报告面 | 零 | `apiFindings` 仍十值、35 条 `docMissing` 逐字不变；`mismatched` / `orphaned` / `missing` 三列仍空 |

---

## 依赖 (Dependencies)

### 运行时依赖

| 依赖 | 用途 | 变化 |
|---|---|---|
| `serde_json` | 键集 / 值域判据的唯一数据面（`Value` / `Map`） | 零 |
| `toml_edit` | `INDEX.toml` 装配（本变更不碰） | 零 |
| `super::meta()` + `super::protocol_key` | 值位允许集的映射规则键派生（零读盘、零第二份清单） | 复用既有 |

### 构建 / 测试依赖

| 依赖 | 用途 | 变化 |
|---|---|---|
| `cargo`（既有 workspace） | 编译 / `cargo fmt` / `cargo clippy` | 零新 crate、零 `Cargo.toml` 条目变化 |
| 既有 `schema_test` / `check_test` / `mod_test` / `contract_test` / `dto_test` 夹具 | 判据语料 | 零新增依赖（`json!` + `include_str!` 既有形态） |

---

## 决策留痕

| # | 决策 | 内容 | 依据 |
|---|---|---|---|
| D-a | **四集的持有形态** = 两张结构键集 + 两张 `type` 值域 + 一份共享注记切片 | 允许集判定写成「结构键（14，静态）∪ 注记切片（5，共享）」，不写两份 19 键字面量 | spec 的 19 键表是**语义内容**，同时明文禁止两张表各抄注记；「14 + 切片」在类型系统里消除双写（R-2 的根因），且注记子集与 `$ref` 兄弟键判据天然同源 |
| D-b | **谓词与切片的持有处** = `api/contract.rs` | `ANNOTATION_KEYS` / `is_annotation_key` / `is_reexport_entry` 落 `contract.rs`；`check::is_pure_ref_alias` 删除 | spec Module Contract 的落点建议；`contract.rs` 已被五处依赖 ⇒ 零新增依赖边；协议词汇单点持有与 `X_FUNCTION` / `X_CONSTRUCTOR` / `X_STATIC` 同形 |
| D-c | **值位根的落点** = `verify_defs` 尾段 | R2–R5 在逐条目循环内（紧随 G1/G4），R1 在循环之后、`verify_class_key_positions` 之前 | spec 的判序约束「新判据排在既有五条 `$defs` 规则、`x-class` 分支与封闭词表三判之后、`verify_class_key_positions` 与降级词表之前」；R1 与 `verify_class_key_positions` 同属全文档单趟，故相邻 |
| D-d | **条目层首命中序** = E → G1 → G4 | `type` 值域先于键集：`array` 一旦被判死，`items` 的错位文案就不是首要问题 | spec 明文「同一层内先判 `type` 值域（E）再判键集（G1）」；G4 随所在层的键集判据同趟 |
| D-e | **值位内部序** = `type` 值域 → 键集（`enum` 特判）→ `$ref` 兄弟键 → G4 → 四个下行口 | `enum` 在键集循环内特判：它是表外键，但 spec 要专属出路（`oneOf` + `const`） | 与条目层同构（先值域后键集），且让 `enum` 的专属文案不被「通用未知键」吞掉 |
| D-f | **文案保留「结构关键字」措辞** | G3 的新文案继续用「结构关键字」四字，并列注记集五项 | 既有三条断言（`verify_defs透传条目不得带结构关键字` / `verify_defs既有规则零回归` / 判序用例）以该串为锚；保留措辞把测试震荡面收缩到语义真正改变处 |
| D-g | **族别常量只喂文案** | `COMPOSITION_KEYS` / `CONSTRAINT_KEYS` 只决定「这属于哪一族」的措辞，判定仍是 allowlist | R-2 的根因是「允许集退化成黑名单」；把两族显式钉成**措辞表**而非判据，新增键必须改 spec 集表才可能被放行 |
| D-h | **映射规则键派生不手抄** | 每趟 `verify_defs` 调一次 `meta()`，把 `common` 的规则名经 `protocol_key` 归一成键集往下传 | R-13：静态 19 键会拒掉 `bootstrap` 自己起草的 `Outcome` 信封与全部手写信封；派生后增删规则自动跟随 |
| D-i | **`items` / `additionalProperties` 只下降对象形态** | 布尔 `additionalProperties` 与 tuple `items` 不继续 `visit_value` | 两者都不是 schema（`false` 是断言、tuple 是数组），下降会把标量当 schema 判；其「键-形态组合」残留与 L2 同族（见 Q1） |
| D-j | **错误面不新增文件前缀** | `verify_defs` 的文案仍是「pointer + 出路」；文件前缀归调用方错误映射 | 与既有 `verify_defs` 全部文案同口径；spec 对四子闸只要求「pointer + 族别 + 出路」 |
| D-k | **`verify_defs` 签名与闸条数不变** | 四子闸是 ⑨ 内新增判据，不新增第十道闸 | spec 明文「闸数仍九道」；既有先例是封闭词表三判（同样塞进 ⑨） |
| D-l | **谓词判定不看值类型** | `{"$ref": null}` 仍判 `is_reexport_entry == true` | 与既有 `is_pure_ref_alias` 的真值面一致（名字合法性是写闸的活，谓词只答分类）；`from_schema` 的第二道门槛（`reexport_target`）已把无目标者挡在两表之外 |

---

## 提案风险的落点

| # | 风险 | 本设计的处置 |
|---|---|---|
| R-1 | 爆炸半径（`additionalProperties` / `type: "array"` / 值位内联 object 是最常用写法） | 每族文案必带一条可执行出路（D-g 的错误面表）；存量实测 14 份零回归作硬闸；收紧清单逐族在 spec |
| R-2 | allowlist 变成新静默源 | D-a（结构性消除双写）+ D-g（族别只喂文案）+ 逐键消费者表在 spec；新增键 MUST 改 spec 集表 |
| R-3 | 值位遍历误伤 `x-function` 内层 | 枚举式根 R1–R5 + `visit_function_value_roots` 只读 `params[].schema` / `returns`；MUST NOT 纯递归（D-c 的遍历器形状） |
| R-4 | 值位 `type` 值域与 `nullable_breakdown` 分叉 | 值域七值 = `nullable_breakdown` 的三形态事实；数组形态「非 `null` 项恰一」（见数据模型的「`type` 值域」表）；纯 null 与 `[X,"null"]` 各留正例 |
| R-5 | G4 推翻两处既有优先级 | 两层同判、同一判据函数（`verify_union_exclusivity`）；整改后 `union_choices` / `nullable_breakdown` 的「优先级」语义留而无害 |
| R-6 | 谓词更名波及源码自证测试 | 用例名与计数锚在测试相位**重算**（影响登记见测试文件表）；本设计固定 `fn` 名（`is_reexport_entry`），六消费面各 1 处调用 |
| R-7 | 生成物零 diff 的前提被破坏 | C8：`src-tauri/Cargo.toml` 与 `tauri.conf.json` 显式列入零改动面 |
| R-8 | 知识文本体量锚 | 债表只落 spec（零改动面表显式列 `archi-knowledge.md` 与其测试） |
| R-9 | 文档句与实现绑定 | C7：文档与实现同批；裁哪条子闸就同批回退对应句子 |
| R-10 | 与姊妹篇交界 | C6「不要修改」表：MUST NOT 为 `allOf` 补渲染；allowlist 是独立事实，继承若来须改本 requirement 的集表 |
| R-11 | explore 三处枚举补正漏 | 值位 `type` 含 `null`、R2 按形状分流、根枚举含 R5 union 分支——三者已进遍历器形状与集表 |
| R-12 | `oneOf` / `anyOf` 并存是新拒收 | G4 文案必写后果（落后一支整段丢 + 两层优先级相反）+ 出路「只留一个」 |
| R-13 | 静态值位允许集会拒掉映射规则自产写法 | D-h：从 `common.json` 派生协议键；`bootstrap` 闭环由测试相位钉（`Outcome` 草稿原样过写闸） |

---

## 验收标准回应

| AC | 落点 |
|---|---|
| AC1 条目层键集与 `type` 值域 | C2 的 `ENTRY_STRUCTURAL_KEYS` + `is_annotation_key`（允许集）、`ENTRY_TYPE_VALUES`（E）、`VALUE_ONLY_KEYS`（专属文案）；判序 D-d |
| AC2 值位封闭 | C2 的 `VALUE_STRUCTURAL_KEYS` + 注记 + `protocol_value_keys`（D-h）、`VALUE_TYPE_VALUES` + 数组形态判据、R1–R5 枚举根 + 四个下行口（D-c / D-i）；内联 object 与 `Outcome` 信封在允许集内 |
| AC3 透传条目与本地 alias | C1 的两个谓词与真值表；C2 的 `$ref` 分支改写（G3 + B1）；C2 的 `verify_union_exclusivity` 两层同判（G4） |
| AC4 判序与不遮蔽 | 首命中判序表（①–⑫）；`x-class` + `additionalProperties` 落 ③、非类条目落 ⑦；闸条数仍九道（D-k） |
| AC5 存量零回归（硬闸） | 数据模型「存量实测」表（14 份逐项 ⊆ 允许集）；C8（版本纪律）；零改动面表（生成物 / bindings / 基线 spec） |
| AC6 判据词汇零变化 | C3（零新 kind / 零档位）；C5（DTO 零字段）；零改动面表的 `drift/report.rs` 行 |
| AC7 谓词单点 | C1（唯一定义）；六消费面：`declared_types`（C3）、`Contract::from_schema`（C1）、`local_defs` / `reexport_defs`（C4）、`def_shape`（C4）、`dto`（C5）；C6（两处早返回保留） |
| AC8 渲染器零分支 | C6（零逻辑改动 + 六个关键字零字面量） |
| AC9 契约面与债表 | C7（`Archi.md` 已落地且只增一条）、零改动面表的 `Archi.schema.json` 行、数据模型的债表（落 spec，MUST NOT 进知识文本） |
| AC10 改动集与版本 | 变更清单（9 实现文件 + 1 契约资产 + 1 版本行）；零改动面表（`src-tauri/Cargo.toml` / `tauri.conf.json` / 基线 spec）；C8 |

---

## 待决问题 (Open Questions)

| # | 问题 | 现状与建议 |
|---|---|---|
| Q1 | 值位 `additionalProperties: false`（布尔）与 tuple 形态 `items`（数组）**不下降也不登记**——它们是「键-形态组合」残留，与 L2 ②③ 同族但未进债表 | 本变更按 D-i 只下降对象形态（不新增判据，避免超出 spec 的四子闸）。**建议**在归档前把这两条补进 spec 的 L2 表（或明确判死），否则下一篇会把它当新发现重挖 |
| Q2 | 值位内联 object 的 `required ⊆ properties` 未判（`contract::verify` 只在条目层判） | 内联 object 整体登记在 L1 ①（允许但无产物）；`required` 的越界判定建议与 A2 的渲染补齐同批落地，本变更不新增判据 |
| Q3 | `verify_defs` 的错误文案不带文件名（既有口径），与 ⑨「第一行自足（含文件 + 期望值 + 出路）」存在历史偏差 | 本变更沿用既有口径（D-j），不夹带错误面重构；建议作为独立清理项（属 `desktop-archi-api` 的错误面口径统一） |
| Q4 | `["string", "null", "null"]` 这类「重复 `null`」被 D-数组形态 判为合法（非 `null` 项恰一个） | 判死会让文案多一档无意义分支；留白下渲染结果与 `["string","null"]` 逐字相同。若评审要求严格，可在判据里加「项数 ≤ 2」一条（同族文案，零新增常量） |
