# desktop-archi-api-check Specification

## Purpose

定义契约判据面：`ArchiApiFindingKind` 十一值封闭词汇与开放 `category`（八值含 `doc`，`doc` 只剩 `docMissing`）、并列段 + 实现段的十一判据求值顺序、判据级二值档位由判据语义类别与元素事实派生（`gate` 字段已退役；`error` = P1 六项恒有 + `apiMissing` 随元素有代码）、报告并列槽位 `apiFindings`（全部条目参与 `status`，其中 `error` 档进 `passed`），以及判据的验证语料与报告数基线（分母 49；`apiRelationMismatch` 299 条存量迁移债 ⇒ `status = errors`）。

## Requirements

### Requirement: 判据级档位由类别与元素事实派生

（元素 `gate` 字段已退役——判据面的档位唯一来源是 `severity(principle, element_fact)`，模型字段里没有任何一项能改变它。）

十一条判据的档位 SHALL 由**判据语义类别（四原则）与元素事实**派生（`severity(kind, element_has_code) -> ApiFindingSeverity`），MUST NOT 引入配置项、环境变量或命令行 flag：

| 原则 | 判据 | 元素有代码 | 元素无代码 |
|---|---|---|---|
| **P1 结构 / 自相矛盾** | `apiShadowing` / `apiRefMissing` / `apiNestedCrossCrate` / `apiConstructorDeclared` / `apiRelationMismatch` / `apiUnexpected` | `error` | `error` |
| **P2 有实现无声明** | `apiUndeclared` | `warn` | `warn` |
| **P3 声明有、实现无** | `apiMissing` | **`error`** | `warn`（「未激活」） |
| **P4 声明有、资产无** | `docMissing` / `schemaMissing` | `warn` | `warn` |
| 判不了 | `apiEntryMissing` | `warn` | `warn` |

- **`error` 档成员**：判据面 = P1 六项（恒 `error`）+ `apiMissing`（元素有代码时；无代码降 `warn`「未激活」）；漂移条目另有 ① 家族的 `unfulfilledDeclaration` / `unusedDeclaration`（**漂移条目**，档位推导同源同函数，见 `desktop-archi-drift`「三类漂移与定级只看引入方」；其**语料单点归 `drift/mod_test.rs`**，本能力的 `api/check_test.rs` MUST NOT 重复）。**结构性安全网仍在**：P3 的 `error` 只在「元素有代码」时成立——新模块 / 预留元素恒 `warn`，契约先行的中间态不会被判红。
- **元素事实的判据 SHALL 单点**：`element_has_code` = 元素 `path` 下存在至少一个源文件（与扫描面同源：`walk_source_files` + 既有归属逻辑）。两条 MUST NOT：**MUST NOT 用 `entry` 可解析**（契约先行的新模块预声明 `entry` 时生成面会 `Resolved` 而文件不在盘）；**MUST NOT 包含「能编过」**（编译错归 `StaticCheck`，两个检查各管一段，否则同一缺陷在两处各报一次且 `ArchiCheck` 隐式依赖静态检查的结论）。
- **「判不了」的降级信号**：P3 判据的取数面是 under-approx，「代码里没有」是缺席证据而非反证（宏 / 动态 import / glob / 内联限定路径 / 泛型 bound / 间接装配）。引用方文件的扫描命中 `scan.unresolved[]` ⇒ 该条 SHALL 降 `warn` 并在 `message` 点名命中的 file / message；与 `apiEntryMissing` 报「判不了」同构。
- **`ApiFindingSeverity` 由三值收为二值**：`Warn` / `Error`（`ALL` 长度 3 → 2，`as_str` 词面不变）；`Off` 退役——它的唯一成员 `apiUndeclared` 已归 P2，「登记但不上报」不再有合法形态。**「收紧路径」随之消失**：不再需要「一类判据一个 change 收紧 `severity()`」，收紧只能通过改判据的**语义类别**（那是一次设计决策，不是一个档位开关）。
- **零运行时开关**：判据档位无配置键、无环境变量、无 flag；元素 `gate` 字段已退役，模型里没有任何能改档位的字段。
- **`warn` 报告即迁移 backlog**：`docMissing` / `schemaMissing` 的条数即「还差多少份资产」，每消一条减一，可单调验证。

#### Scenario: 模型无 gate 字段而判据照报

- **WHEN** 合成语料中存在若干无可用入口元素
- **THEN** 每个无可用入口元素各产一条 `apiEntryMissing`（判据级 `warn`）

#### Scenario: 零运行时开关

- **WHEN** 审查判据档位的来源
- **THEN** 唯一来源是 `severity(kind, element_has_code)`；无配置键、无环境变量、无命令行 flag、无模型字段可改档位；`ApiFindingSeverity` 恰二值（`Warn` / `Error`），`Off` 零命中

#### Scenario: 元素事实的两档（P3）

- **WHEN** 同一份模型里两个元素各声明一个代码中不存在的 op：`A` 的 `path` 下有源文件、`B` 的 `path` 指向空目录（新模块预留）
- **THEN** `A` 得一条 `apiMissing`（`error` 档）⇒ `status = errors`、`passed = false`；`B` 得一条 `apiMissing`（`warn` 档、`message` 含「未激活」）⇒ 只把 `status` 抬到 `warnings`，`passed` 仍 `true`

#### Scenario: 档位只由类别与元素事实决定

- **WHEN** 对同一模型改写某元素的无关键（如 `summary`）后重跑检查
- **THEN** `apiFindings` 的条数、`kind`、档位与 `status` / `passed` 逐字相同——`severity()` 的入参只有判据类别与元素事实

#### Scenario: 不可判降级

- **WHEN** 某元素声明 `foo`、代码未导出 `foo`，而该元素的引用方文件命中 `scan.unresolved[]`（宏生成 `mod`）
- **THEN** 该条落 `warn`（`message` 点名 `unresolved` 的 file 与 message），`passed` 不因它变假；去掉该 `unresolved` 后同一条转 `error`

#### Scenario: 完备性判据转 warn

- **WHEN** 某元素 schema 在盘、声明了 2 个 op，代码额外导出 3 个未声明 op
- **THEN** 产出 1 条 `apiUndeclared`（`warn` 档，`occurrences` 聚合三处），`status = warnings`、`passed = true`；同一元素第二次运行读数相同

### Requirement: 报告并列槽位 apiFindings

`ArchiDriftReport` SHALL 保留**并列**字段 `api_findings: Vec<ArchiApiFinding>`（线格式 `apiFindings`），MUST NOT 与 `errors` / `warnings` 混装：

- **纳管子集退役（本变更唯一的 `status` 推导换面）**：判据不再分区——**全部** `apiFindings` 条目参与 `status`：任一 `error` 档 ⇒ `status = errors`；全为 `warn` 且有条目 ⇒ `status = warnings`；空 ⇒ 不抬状态。理由：`error` 档的触发条件本身已蕴含「该元素接口 / 代码都在位」（P3 的 `error` 需要元素有代码 ∧ schema 在盘），故不需要第二层「承诺是否成立」的筛选；而 `docMissing` 也不再需要「永不纳管」这一豁免（它的档位是 `warn`，抬不动 `passed`）。
- **`passed` 判据（含义换面，形状不变）**：

  ```text
  passed = errors 空 ∧ model.structuralErrors 空 ∧ error 档 apiFindings 空
  ```

  三个合取项逐字保留；变的只是 `error` 档的成员（P3 家族三条：`apiMissing` + ① 家族 `unfulfilledDeclaration` / `unusedDeclaration`）。`warn` 档条目（含 `docMissing` / `schemaMissing` / `apiUndeclared`）MUST NOT 影响 `passed`。
  - **不变量**：`status == errors ⟺ passed == false` SHALL 恒成立——`apiFindings` 的 `error` 档是唯一能把 `status` 抬到 `errors` 的契约面路径，且它同时进 `passed`（无旁路）。
- **`derive_status` 分档**：`warnings` 分支条件收为「`warnings[]` 非空 **或** `apiFindings` 非空且无 `error` 档」；`errors` 分支为「`errors[]` 非空 **或** 结构错 **或** `apiFindings` 含 `error` 档」；`skipped` / `noChanges` 的先后序与语义逐字不变。
- **聚合与稳定序**：`apiFindings` SHALL 按 `(kind, element, target)` 稳定排序（同 `kind` 内按元素 FQN 字典序），使报告可逐字 diff；命中点复用 `occurrences` 聚合。
- **词汇组表述校准**：报告自带封闭词汇仍三组（`status` / 漂移条目 `kind` / 契约判据 `kind`）——**观察项组随 `observations` 字段退役**（见 `desktop-archi-drift`「报告结构与 status 五值」）；`ArchiApiFindingKind` 由十值扩为**十一值**。
- **判定单源**：`api_findings` 的装配 SHALL 在 `crates/core/archi/src/drift/mod.rs` 的 `check()` 内单点完成（调 `api::findings`）；命令面（`archi_drift`）与门禁面（`LocalArchiCheck`）产出 SHALL 逐字段相等（除 `timestamp` / `change` 与落盘路径）。
- **呈现面**：`apiFindings` SHALL 经架构页左栏「契约」视图与右栏「警告」分段（元素判据 `Alert`）呈现（`desktop-archi-contract-panel`），两处 MUST NOT 重算判据、MUST NOT 对同一报告二次 invoke。
- **`REPORT_VERSION` 4**：本条登记报告的契约判据槽位随 `version 4`（字段面净删除 `observations`，见 `desktop-archi-drift`）。

#### Scenario: 稳定序与聚合

- **WHEN** 同一元素声明 3 个 op 而代码全都未导出，另有两个元素各命中一条 `schemaMissing`
- **THEN** `apiMissing` 恰一条（`occurrences` 含 3 项），`schemaMissing` 各元素一条；整体排序为 `(kind, element, target)` 稳定序，两次运行逐字相同

#### Scenario: 命令面与门禁面同源

- **WHEN** 以同一 root 分别经 `archi_drift` 命令与门禁 runner 触发检查
- **THEN** 两份报告的 `apiFindings` / `status` / `passed` 逐字段相等（含排序、`category` 与档位）

#### Scenario: 存量资产债只抬黄灯

- **WHEN** 报告含 35 条 `docMissing` + 33 条 `schemaMissing`（全 `warn`）、`errors` 为空且无结构错
- **THEN** `status = warnings`、`passed = true`；MUST NOT 把 `status` 抬成 `errors`、MUST NOT 阻断门禁

#### Scenario: P3 的 error 档进 status 与 passed

- **WHEN** 报告含 1 条 `apiMissing`（该元素 schema 在案、`path` 下有源文件）、`errors` 为空且无结构错
- **THEN** `status = errors`、门禁步 `passed = false`（不变量保持）；把该元素 `path` 指向空目录（元素无代码）后同一条降 `warn` ⇒ `status = warnings`、`passed = true`

#### Scenario: 纳管退役的双向对拍

- **WHEN** 对同一份报告分别取 `status`、`passed` 与 `apiFindings` 的档位分布
- **THEN** 「含 `error` 档」⟺`status = errors`⟺`passed = false` 三向同真同假；两次运行逐字相同；源码内零 `gating_findings` 符号

### Requirement: 契约判据的验证语料与报告数基线

契约判据的正确性 SHALL 以**报告数逐项对拍**验证（存量债务即验证语料），并 SHALL 有语料守护：

- **基线表（本仓当前读数；分母 = `path` 非空的 **49** 个元素）**：`apiRelationMismatch` **299**（A1 公共导出面扩射程后的存量迁移债；53 个 `(from, to)` 对、去重 219 个 `(to, name)`）、`apiEntryMissing` **30**、`docMissing` **29**、`schemaMissing` **27**、`apiUndeclared` **1**、`apiMissing` **0**、`apiUnexpected` **0**、其余四值各 **0**；合计 **386** 条；`status = errors`、`passed = false`（299 条 `apiRelationMismatch` 为 P1 恒 `error`，进 `passed`）。存量迁移待后续数据面 change 补进目标 schema 的 `properties` 后逐项归零。
- **基线表是历史快照（`rust-reexport-alias-materialization` 留痕）**：上表之后，Rust 取数器全 kind 物化使 `apiUndeclared` 另增三条名——`Backend.Core.Archi` 的 `DiagnosticKind` / `Report`（同别名两条去重为一条）与 `Backend.Core.Workflow` 的 `BootstrapProject`（见「apiUndeclared 报出的名字去重」的「新基线口径」）；三条均为 P2 恒 `warn`，不抬 `passed`。本表不逐次回写，读数以最新 `archi_check` / change `reports/` 为准。
- **A1 扩射程的读数变化**：`apiRelationMismatch` 射程由「内部 class」扩到「目标接口协议公共导出面（`properties` 键）」后，本仓存量 299 条缺席（179 条 `$defs`-only + 120 条接口协议里完全没有；去重 219 个 `(to, name)`、53 个 `(from, to)` 对）。存量策略为「规则先发、数据面后续 change 补契约」——本仓现在是 `status = errors` / `passed = false`，MUST NOT 用 `ignore` 豁免绕过。
- **判定口径**：报告数与基线表**逐项相等**即「检查能正确提示」。多于基线 = 假阳，少于基线 = 假阴，两者都是检查器缺陷——MUST NOT 以「报告少就是代码干净」自我解释；本段总数与分母都变过，故必须**逐 `kind` 对**，不能只看总数。
- **基线须显式留痕**：数字写入 change 报告（`reports/`）与实现期实测对照；数字变更 SHALL 在报告内说明成因，MUST NOT 直接在代码里改期望数。基线表本身**不写进断言**（易随元素增减漂移），断言只锚定「实现期留痕的实测表与报告逐项相等」。
- **语料守护（两层，各有 owner，本变更不新增文件）**：① **判定面逐判据用例**由 `crates/core/archi/src/api/**` 的既有 sidecar 用例承担（十一值各自正反例、两支互斥与首错、pair 锚点四条（含关系名字 / 类别）、嵌套与透传、生成物渲染两侧键集一致）；用例 MUST 落在既有 sidecar 内，**MUST NOT 新增 `api/**` 文件**。② **crate 级报告面语料**沿既有 `tests/corpus/drift/` + `tests/golden_test.rs` 的 `DRIFT_CASES` 登记面驱动，快照为 `expected/<case>.<mode>.json`；既有 `api-class-missing` case SHALL 保持非空 `apiFindings`（公共 class 缺实现 → `apiMissing`）；`apiSignatureMismatch` 退役，class 成员 / 签名归编译器（`E0046` / `E0053`）；新增 case 未登记即红。golden 更新 SHALL 沿既有 `DESKTOP_GOLDEN_REWRITE=1` 显式重写并人工确认。
- **首错改写与词汇收缩会改动金样读数**：三值删除后，含这三种判据的 case 条目数下降乃**预期**；每条变化 SHALL 在 change 留痕中说明成因。代码注释里「与 ① 独立、MUST NOT 与 ② 双报」一类纪律句 MUST 同批改写。
- **MUST NOT 把本仓模型与资产塞进 crate 语料**逐字沿用；`reports/archi/` 是门禁运行时产物（不入库、不作判红面）。
- **末行归零的前提（必须说准）**：「全 0」的前提是**按现有实现写接口定义**——schema 里只声明已有的 op / 类型，未写的归 `apiUndeclared`（`off`，不产出）。若反过来「先写 schema 再补实现」，`apiMissing`（`error`）会立刻红——这正是 `error` 档的用途。
- **语料覆盖的已知缺口（就地留痕）**：判定面用例**不新增 sidecar 文件**（撞上既有计数断言），其正反例落在既有文件内；因此「十一判据各自正反例」一句 MUST NOT 被读成「十一判据各有独立语料文件」。兜底只剩两层——crate 级 `corpus/drift/` 金样（不经本仓模型）与本仓实测留痕。
- **生成器正确性由自身单测守护**：`verify`（零 diff + 编译器）覆盖不到生成器自身的 bug——渲染、装配、抽取三面各有逐字段断言。

#### Scenario: 契约面未启用时零判据

- **WHEN** 观察根下 `graph/model/` 存在且一级为六个 `NN-<域>.toml`，但没有任何 `declared` 元素的 schema 在盘时跑一次全量检查
- **THEN** `apiFindings = []`，`errors` / `warnings` / `status` 与不加契约面时逐字相同；MUST NOT 产 `docMissing` / `apiEntryMissing`

#### Scenario: 接口在盘后全量纳入

- **WHEN** 同一根下给某 `api = declared` 元素补入合法 `<叶段>.schema.json` 后重跑
- **THEN** 契约面转为启用，全部 `path` 非空元素（49 个）参与判据，产出基线表所述读数（该元素自身零命中；存量 `apiRelationMismatch` 299 条持久在案）

#### Scenario: 报告数与基线表逐项相等

- **WHEN** 以本仓根跑一次全量检查并统计 `apiFindings` 按 `kind` 的分布
- **THEN** `docMissing = 38`（35 条 `declared` 缺派生 md + 3 条 `api = none` 缺派生 md）、其余九值各 0；11 个两份资产齐全的元素零判据；`status = clean`、`passed = true`

#### Scenario: 假阳与假阴都可辨

- **WHEN** 人为让某「派生 md 缺失」的元素漏报 `docMissing`（假阴），或让某派生 md 已在盘的元素也被判 `docMissing`（假阳）
- **THEN** 前者使 `docMissing` 由 38 变 37（少于基线）；后者使该桶变 39（多于基线）；两种偏离都判为检查器缺陷，MUST NOT 更新基线表放行

#### Scenario: 词汇收缩零读数漂移

- **WHEN** 对改动前后各跑一次全量检查，逐 `kind` 比对
- **THEN** 十值桶与三值删除前的九值桶逐项相等（被删三值桶原本为 0）；唯一差异在 `docMissing` 的 `message` 文案；`status` / `passed` / `model` / `scan` 逐字相同

#### Scenario: sidecar 计数不变

- **WHEN** 运行既有「零第二套判据语料目录」用例
- **THEN** `crates/core/archi/src/api/**` 的 sidecar 计数与改动前相同（新用例全落在既有文件内），`tests/corpus/api/` 仍零存在

#### Scenario: 判定面用例与报告面语料各司其职

- **WHEN** 运行 sidecar 用例与 `DRIFT_CASES` 驱动面
- **THEN** 前者逐判据覆盖正反例（由 `check::check` 直驱断言）；后者逐 case 驱动 `scan → drift::check → 报告`，每 case 的 `apiFindings` 与 `expected/<case>.<mode>.json` 逐字段一致（含 `kind` / `category` / `element` / `target` / `occurrences` 计数）；`.schema.json` 相关 case 的夹具改为「schema 在盘 / 缺席」两态而非「md fence 形态」

#### Scenario: 新 case 未登记即红

- **WHEN** 新增 `corpus/drift/<case>/` 却未登记进 `DRIFT_CASES`，或登记了而 case 目录不存在，或旧金样未重写而缺 `apiFindings` 键
- **THEN** 三种情形各报红并点名该 case（缺失键 MUST NOT 静默补默认值）；golden 变更只经 `DESKTOP_GOLDEN_REWRITE=1` 显式重写并人工确认


### Requirement: 契约判据词汇封闭十一值与开放分类

契约判据 SHALL 归入**平行封闭枚举** `ArchiApiFindingKind`（**十一值**，线格式 camelCase），MUST NOT 并入既有 `ArchiDriftKind`：

| 枚举值 | 线格式词 | 语义 | 类别 |
|---|---|---|---|
| `ApiEntryMissing` | `apiEntryMissing` | **该元素没有可用入口**：`entry` 未声明（`Absent(Undeclared)`）**或**判为不可用（形态非法 / 文件不在盘上，`Invalid(_)`）——越界与同入口已搬装载期为 `entryOutsidePath` / `duplicatePath`，检查期不可达。解析链与四条判据见 `desktop-archi-api`「生成物落点与入口查找」 | `entry` |
| `ApiMissing` | `apiMissing` | **有约定无兑现**：接口定义的 `properties` / `$defs` 声明的 op / 类型在代码里不存在 | `contract` |
| `ApiUndeclared` | `apiUndeclared` | 代码有 `external` 面但接口未声明（**唯一完备性判据**；本变更起 `warn`，见「判据级档位」） | `contract` |
| `ApiRelationMismatch` | `apiRelationMismatch` | 关系 `apis` / `types` 的名字不在目标元素的接口协议公共面（`properties` 键）——未导出 / 内部定义 / 协议里完全缺席都算；目标无 `Contract`（`api = none` / `path` 空 / schema 不在盘）跳过不报，留白面（空 `properties`）照报。**公共导出名可进任一清单**：值 / 类型由消费侧种类判据决定（`desktop-archi-drift`「消费侧依赖种类与严格对账」），本判据 MUST NOT 再做单侧类别限制 | `relation` |
| `ApiUnexpected` | `apiUnexpected` | 留白被违反（**单形态**）：`api = none` 而 `<叶段>.schema.json` 在盘 | `entry` |
| `ApiShadowing` | `apiShadowing` | 父 `$defs` 与子元素 `$defs` 类型名交集非空 | `reexport` |
| `ApiRefMissing` | `apiRefMissing` | 跨模块 `$ref` 目标缺失 / 目标未 `declared` / 引用方与目标不同 crate / 目标为引用方祖先 / 目标未导出。**射程含 `properties` 层的外部 op 指针**（`properties.<k> = { "$ref": "<rel><叶段>.schema.json#/properties/<op>" }`，op 指针定义归 `desktop-archi-api`）：目标元素 / 目标文件 / 同 crate / 非祖先同上；且目标 `public_surface` 的 `<op>` 键**类别须为 Function**（类型 / class 同判本值） | `reexport` |
| `ApiNestedCrossCrate` | `apiNestedCrossCrate` | 嵌套元素父子分属不同 crate | `nesting` |
| `ApiConstructorDeclared` | `apiConstructorDeclared` | **模块级**接口的 `properties` 声明了构造器名（构造器由生成器产出：零字段 `object` 自动 `new()`、类型级走 `$defs.<T>.x-constructor`；`$defs` 内的构造入口 MUST NOT 触发本值） | `constructor` |
| `DocMissing` | `docMissing` | **文档未就位**（单成因）：派生的 `<archi_models_dir>/<分层目录…>/<叶段>.md` 不在盘 | `doc` |
| `SchemaMissing` | `schemaMissing` | **接口未就位**（本变更新建，单成因）：`api = declared` 而其 `<叶段>.schema.json` 不在盘。「留白」的正规形态是空 schema（`$defs {}` + `properties {}`）⇒ 「已声明的空」不触发本值；`api = none` 元素无接口面期望 ⇒ 零本值 | `schema` |

- **`schemaMissing` 的三条边界（防与留白混淆）**：① 空 schema 在盘 ⇒ `present = true`、零判据（它是「看过、确实没有要声明的接口」的机器可读版本）；② 文件缺 ⇒ 本值一条（不再以「零判据」表达，基线「schemaMissing 归后续 change，本期以停摆 / 跳过表达」的口径**作废**）；③ schema 在盘但装载校验失败 ⇒ 仍是 `ApiError` **停摆**（整份报告不产出），MUST NOT 产出半真 `apiFindings`。
- **`docMissing` 与 `schemaMissing` 各自独立成条**：同一元素可同时报两条（两份资产的独立缺口），MUST NOT 互相遮蔽、MUST NOT 合并为一条；这一条是本变更对「同元素只一条」纪律的**显式豁免点**，理由是该纪律服务「同一个缺口不双报」（对象唯一），而文档与接口是两个对象。
- **`apiUnexpected` 保留**：`api` 二值字段本变更不动，故「声明无接口面却在盘」仍是自相矛盾（P1、恒 `error`）；其退役随 `api` 字段收缩（`archi-model-field-shrink`）。
- **`category` SHALL 仍为开放值集字符串（MUST NOT 设枚举、MUST NOT 设 `ALL`）**，取值集**扩为八值**：`entry`（`apiEntryMissing` / `apiUnexpected`）/ `contract`（`apiMissing` / `apiUndeclared`）/ **`relation`（`apiRelationMismatch`）** / `reexport`（`apiShadowing` / `apiRefMissing`）/ `nesting`（`apiNestedCrossCrate`）/ `constructor`（`apiConstructorDeclared`）/ `doc`（`docMissing`）/ **`schema`（`schemaMissing`）**。MUST NOT 把 `schemaMissing` 塞进 `doc` 组（两组由前端 chip 聚合，混组会让「接口债」被读成「文档债」）。
- **`ALL` 与 `as_str` / `severity` 三方对拍**：`ArchiApiFindingKind::ALL: [Self; 11]` SHALL 与 `as_str` 逐值对拍、与 `severity(kind, _)` 的取值面相容（每个变体都有派生结果）；新增变体未补入 `ALL`（长度断言）即测试红。
- **条目形状**：`ArchiApiFinding { kind, category, element, target, message, occurrences }` 逐字不变（`occurrences` 复用 `ArchiDriftOccurrence`）。

#### Scenario: 与既有漂移词汇互不混用

- **WHEN** 审查 `ArchiApiFindingKind` 与 `ArchiDriftKind` / `ArchiCheckStatus`
- **THEN** 三组词汇各自单点定义、互不复用；`ArchiDriftKind::ALL` 为九值（词表见 `desktop-archi-drift`）

#### Scenario: none 元素不再报入口缺失

- **WHEN** 构造一个 `api = none` 且无可用入口（无 `entry`、目录型根无 `index.ts(x)`）的元素
- **THEN** 该元素零 `apiEntryMissing`；若其派生 md 不在盘则恰一条 `docMissing`

#### Scenario: 类型级构造器不产该判据

- **WHEN** 某 `api = declared` 元素的 `$defs.Store` 带 `"type": "object"` + `"x-class": true` + `"x-constructor"`（`params` 非空）与一条返回本类型的 `x-static`，而模块级 `properties` 无构造器名
- **THEN** 该元素零 `apiConstructorDeclared`、零 `apiMissing`（`$defs` 条目不是模块导出比对的对象）；`ArchiApiFindingKind::ALL` 为十一值、`category` 为八值

#### Scenario: 模块级构造器名仍判

- **WHEN** 同一元素在模块级 `properties` 写 `new`（带 `x-function`），同时在 `$defs.Store` 写 `x-constructor`
- **THEN** 恰一条 `apiConstructorDeclared` 点名模块级 `new`（`$defs` 的构造入口不在射程）；文案给出路「类型级构造用 `$defs.<T>.x-constructor`」

#### Scenario: 十一值词汇三方对拍

- **WHEN** 遍历 `ArchiApiFindingKind::ALL`、`as_str` 与 `severity(kind, _)`
- **THEN** 十一项一一对应、线格式词唯一且与语料词一致；从 `ALL` 删掉一项或新增变体未补 `ALL` 时测试红；`ALL` 长度恰 11

#### Scenario: schemaMissing 与留白可分

- **WHEN** 三个 `api = declared` 元素：一为派生 md 与 schema 都在盘且 schema 为空（`$defs {}` + `properties {}`）、一为 md 在盘而 schema 缺、一为 `api = none` 且 schema 缺
- **THEN** 前者零判据；中者恰一条 `schemaMissing`（`category = schema`）；后者零 `schemaMissing`（无接口面期望）

#### Scenario: 两份资产的缺口并存

- **WHEN** 某 `api = declared` 元素的派生 md 与 schema 都不在盘
- **THEN** `apiFindings` 内恰两条：一条 `docMissing` + 一条 `schemaMissing`（各有自己的 `message`），MUST NOT 合并、MUST NOT 只留一条

#### Scenario: category 八值无空组

- **WHEN** 遍历十一判据值并取 `category_of`
- **THEN** 八组各自至少一个成员（`doc` 只剩 `docMissing`、`schema` 只有 `schemaMissing`）；无第九值、无空串、无空组；`apiUnexpected` 仍落 `entry`、`apiConstructorDeclared` 仍落 `constructor`

#### Scenario: apiRefMissing 射程含 properties 层 op 指针与类别判

- **WHEN** 分别构造父元素 `properties.ask_validate = { "$ref": "./Orchestration/Ask.schema.json#/properties/validate" }`（目标 `Ask` 有 `validate` 且类别 Function）；另构造目标键是类型（如 `#/properties/AskQuestion`）与同 crate 兄弟元素作目标
- **THEN** 第一例零 `apiRefMissing`（同 crate 子元素、非祖先、目标导出且类别 Function）；第二例恰一条 `apiRefMissing`（文案点名目标键类别非 Function）；第三例（同 crate 兄弟）零 `apiRefMissing`；跨 crate / 祖先 / 目标 `api = none` / 目标文件不在盘各一条 `apiRefMissing`

### Requirement: 十一判据的定义与求值互斥顺序

检查 SHALL 对每个 **`path` 非空**的元素求值，顺序固定、分两段——**并列段（不短路）+ 实现段（单支首错）**：

```text
并列段（两步资产判据 + 一条入口判据；三步并列、各报一条、互不遮蔽）
  ⓐ schemaMissing   `api = declared` 且 `<叶段>.schema.json` 不在盘
  ⓑ docMissing      派生 `<叶段>.md` 不在盘
  ⓒ apiEntryMissing entry_state = Absent(Undeclared) / Invalid(_)
                     （**本变更：由实现段 ② 提升为并列段 ⓒ**）

实现段（单支首错；资产不在盘则相应步骤无对象）
  ① schema 不在盘 ⇒ 实现段短路（无声明集可判；MUST NOT 报 apiMissing）
  ② apiMissing      schema 在盘时：接口声明 op / `$defs` 类型 / 公共 class 成员而代码导出集里没有（**存在性按 `kind + name`**：op 与成员认 `Function`、类型认 `Type` 系；type-only 面收窄后同 kind 仍算实现）；class 成员的「代码导出集」含取数器物化的**继承链成员**（`owner` = 派生类型）与 class 未声明构造器时的**隐式默认构造器** `new`（`owner` = 类名；链上已有构造器时由继承物化承担），判据仍按 `owner == class` 精确匹配
  ③ 一致性判据      schema 在盘时：apiConstructorDeclared
  ④ apiUnexpected   `api = none` 而 `<叶段>.schema.json` 在盘（P1，排在该支第一位）

pair 锚点（不进元素循环，与元素锚点并列、互不挤占）
  ⓐ apiNestedCrossCrate → ⓑ apiRefMissing → ⓒ apiShadowing → ⓓ apiRelationMismatch
```

- **`api = none` 元素的求值链（本变更重写）**：`apiUnexpected`（P1，在盘即报）→ `docMissing`（P4，并列段 ⓑ）→ `apiEntryMissing`（并列段 ⓒ，入口不可用时一条，warn）。它 MUST NOT 报 `apiMissing` / `schemaMissing`（无接口面期望、无声明集）；MUST NOT 因「无公共 API」跳过入口判据。
- **`apiEntryMissing` 的触发面 = 所有 `path` 非空元素（本变更）**：`entry` 三态里只有「未声明」与「形态非法 / 不在盘」产这一条；`entry = "none"` 产 **零** finding。`api = none` 元素 MUST NOT 再被豁免——「没有门」与「明说无公共 API」是两个事实，前者只能由 `entry = "none"` 表达。这条同时删掉 `check.rs` 里 `match element.api { ApiStatus::None => continue }` 的分支：`api = none` 元素照常过入口判据，再走自己的 `apiUnexpected` / `docMissing` 支。
- **`entry = "none"` 的求值链**：入口判据零条目；其余判据（`apiUnexpected` / `docMissing` / `schemaMissing`）照常按 `api` / 资产事实求值。`entry = "none"` MUST NOT 被读成 `Absent(Undeclared)`——三态的第二态在判据面是「零 finding」，第一态是「一条 warn」。
- **`EntryProblem` 恰两值（本变更收缩）**：`Malformed`（I2 形态非法）与 `NotOnDisk`（存在判据，契约先行合法），两者同属 warn 面。`OutsidePath` / `Duplicated` 已搬装载期为 `DiagnosticKind::entryOutsidePath` / `duplicatePath`——检查期根本看不到那样的图，MUST NOT 在判据面保留第二份入口越界 / 重复探测。
- **并列段并列的理由（本变更扩充）**：`docMissing` 与 `schemaMissing` 是两个对象的两份缺口，短路任一方都会让另一方的债**结构性隐身**——本仓实测「有 schema 的元素必已有 md」，若按单链先判 `schemaMissing`，同 33 个元素的 `docMissing` 会被遮（只剩 2 条 `api = none` 元素的可见）。故并列段 MUST NOT 短路、MUST NOT 与实现段共用一个「同元素只一条」的名额。`apiEntryMissing` 与它们并列而不互遮：一个元素可以同时缺入口、缺 schema、缺文档，三条各报；更硬的理由是同一份实测——`schemaMissing` 的 33 个元素里绝大多数未声明 `entry`，若入口判据留在实现段 ②，① 的短路会让这些入口债同样隐身，`api = none` 豁免一删就会出现「参与面扩大、命中面反而缩小」的假读数。
- **实现段单支首错**：同一元素在该段内只产一条（②优先于③④、③优先于④）——因为它们判的是**同一个对象的同一类缺口进阶**。`apiEntryMissing` 仍 MUST NOT 收紧为 `error`：它报的是「判不了」而不是「判错了」（设计阶段的半成品是合法状态）；41 条 warn 不阻断 `passed`。
- **④ 的位置**：`apiUnexpected` 与文档 / 接口是否在盘无关，恒 `error`；它在 `api = none` 支内排第一，理由与基线一致——不让「没文档」遮住「放错位置的接口」。
- **ⓒ 的判定 SHALL 单点取自 `paths::entry_state`**：`Resolved` ⇒ 入口成立（零条）；`Absent(Undeclared)` / `Invalid(_)` ⇒ 一条 `apiEntryMissing`；`Absent(Disabled)` ⇒ 零条。判据面 MUST NOT 自行判文件存在性、MUST NOT 保留第二份入口探测、MUST NOT 由 `path` 类型推入口。
- **③ 的声明集 / 导出集口径（本变更扩写 face / owner 口径）**：声明集 = 接口 `properties` 的 `x-function` 键集 **∪ op reexport 键集**（`properties.<k>` 带外部 op 指针者——它同样是模块 op，装入 `contract.ops`、`signature = {}` 且 `reexport = Some(…)`；定义归 `desktop-archi-api`）（**构造器双向都不参与比对**：`x-function` 键与其 op reexport 别名键均在写闸被拒；schema 不在盘 ⇒ 无声明集 ⇒ ②③ 零判据）；导出集 = 元素在本元素边界内的 `external` 代码导出（Rust 经 `pub mod` 链或 `pub use` 白名单可达的 `pub fn` / trait impl 方法，**后代元素的模块子树不入集**；TS 经**入口导出闭包**可达的导出，定义见 `desktop-archi-api`「TS 导出闭包的取数面」，本能力 MUST NOT 另立第二份口径）。实现的存在**按值面与身份判**：模块 op 按名字判（契约 `owner` 只作见证路径限定词——缺省 `super::<op>`、有值 `super::<owner>::<op>`，不参与身份）；公共 class 成员按**代码侧声明容器（`ApiSymbol.owner` = 类名）+ 成员名**判。符号存在性 SHALL 按 `kind + name` 判、**不按 `face` 分叉**：`export type {…}` 把面收窄为 `Type` 后符号仍存在（函数 / class 成员 / `$defs` 类型各按 kind 认领），实现存在性不由脚本保证（见下条「TS 已知缺口」）。名字比较 SHALL 以 schema 符号键与代码标识符**逐字相等**为准（schema 键即元素语言的源码标识符；Rust 关键字位先经 `field_ident` 归一为 `r#` 形态），MUST NOT 做跨语言大小写转换或驼峰归一；**TestOnly 符号（`#[cfg(test)]` 子树）MUST NOT 计入实现存在性**——它有 `pub` 形态但只在测试编译单元存在；签名与成员完整性归编译器（生成 trait 的 `E0046` / `E0053`、签名见证的 `E0308`），脚本不做归一化比较。
- **`apiUndeclared` 只读 `<叶段>.schema.json` 的 `$defs` 键集**，MUST NOT 并读 markdown（markdown 无结构）；生成物的伴生名（顶层 class struct / `<C>Protocol` / `<C>Constructor` / 函数类型别名 `<F>`）计入声明集，不算未声明；其声明集前提依赖 schema 在盘。**`type_only` 来源的符号 MUST NOT 计入 `apiUndeclared`**：type-only 面收窄（`Value → Type`）保留的既有引用不是新承诺，把它们算成「导出未声明」会把 `export type {…}` 的存量用法当新债。
- **pair 锚点的形状与内部序**逐字不变（nested → ref → shadowing）；pair 锚点 MUST NOT 引用 `Model.relations`。
- **零第二份判定**：十一条判据 SHALL 只有一处实现（`crates/core/archi/src/api/check.rs`），命令面与门禁面 MUST NOT 各写一份。
- **零启用前置（逐字保留）**：判据面 MUST NOT 有「接口面是否启用」这一层——`api::enabled` 退役，全部 `path` 非空元素**恒参与**判据（本仓 48 个），不存在「部分元素豁免」的中间态，也不设白名单或开关。冷启动态由 `schemaMissing` / `docMissing` 的读数表达。

#### Scenario: 接口声明 op 而代码无

- **WHEN** 元素 schema 在案、入口存在，`properties` 声明 `parse` 与 `all_conclusions` 两个 op，代码只有 `parse`
- **THEN** 报一条 `apiMissing`，点名 `all_conclusions`；同元素不再出第二条实现段判据（首错）

#### Scenario: class 成员 / 签名归编译器

- **WHEN** 接口声明公共 class `Widget`（构造 / 静态 / 方法）与 function `parse`，代码分别写 `impl WidgetProtocol for Widget` 与 `pub fn parse`，签名故意与契约不一致
- **THEN** 判据面零 `apiMissing`（存在性 / 身份成立）且零签名判据（已退役）；签名不符由编译器报 `E0046` / `E0053` / `E0308`；脚本 MUST NOT 归一化比较签名

#### Scenario: TS 导出类型轴分流（存在性不看面）

- **WHEN** TS 元素的 schema 声明 op `helper` 与 `$defs` 类型 `Shape`，代码只写 `export type { helper, Shape } from './x'`
- **THEN** 判据面零 `apiMissing`：`helper` 以 `Function` kind、`face = Type` 满足 op 的存在性，`Shape` 以 `Type` kind 满足类型存在性；同一类型导出 MUST NOT 触发 `apiUndeclared`（`type_only` 来源排除）。**已知缺口**：脚本不保证 `helper` 有可调用的值实现——TS 无编译期见证，由基于接口定义的契约单测兜底

#### Scenario: TS class 成员按代码侧 owner 匹配

- **WHEN** TS 元素声明公共 class `Widget`（构造 / 静态 / 方法），代码写 `export class Widget { constructor() {} run() {} static refresh() {} }`
- **THEN** 判据面零 `apiMissing`（成员 owner = `Widget`，构造器映射 `new`）；把代码改成 `export type { Widget } from './x'` ⇒ class 与成员只收窄为 `Type` 面（`type_only` 标记），成员仍按 owner + 名字满足存在性，零 `apiMissing`；实现存在性由契约单测兜底

#### Scenario: 继承链成员算实现

- **WHEN** schema 声明公共 class 的成员 `run`，代码侧 `run` 由继承链提供（TS `class Widget extends Base` 的 Base 方法；或 Rust `trait Derived: Base` 的 Base 方法 / `impl Base for Widget` 未覆盖的默认方法）
- **THEN** 判据面零 `apiMissing`——取数器已把继承成员物化为派生类型的成员（`owner` = 派生名），判据仍按 `owner == class` 精确匹配，MUST NOT 改成按名字跨 owner 匹配；把祖先方法删掉 / 改成 `private` ⇒ 仍报一条 `apiMissing`

#### Scenario: 抽象类的声明成员算实现

- **WHEN** schema 声明公共 class 的方法 `run` 与函数类型属性 `handler`，代码写 `export abstract class Base { abstract run(): void; abstract handler: () => boolean; }`
- **THEN** 判据面零 `apiMissing`——`abstract` 方法与函数类型属性是抽象类的公开类型面（成员声明即存在性，实现归子类 / 编译器）；非 `abstract` 的无 body 签名（重载 / ambient）与 `declare` 字段仍不算实现，命中即报

#### Scenario: 隐式构造器算构造实现

- **WHEN** schema 在 `$defs.Widget.x-constructor` 声明零参构造入口，代码写 `export class Widget { run() {} }`（未写 `constructor`）
- **THEN** 判据面零 `apiMissing`——语言默认构造器已由取数器物化为 `new`（`owner` = `Widget`）；代码显式写 `private constructor() {}` ⇒ 语言不再提供隐式构造器、私有构造不进公共面，仍报一条 `apiMissing`

#### Scenario: 构造器声明即契约自身矛盾

- **WHEN** 接口 `properties` 声明 `new`（`x-function`）而代码的 `new()` 由生成器产出
- **THEN** 报一条 `apiConstructorDeclared`，**不**同时报 `apiMissing`

#### Scenario: pair 锚点不引用 relations

- **WHEN** 构造「父 `$defs` 与子元素 `$defs` 类型名交集非空」且父子在模型里没有 `[[relation]]` 边
- **THEN** 仍报一条 `apiShadowing`（`element` = 父、`target` = 子）；模型零结构诊断

#### Scenario: entry 三态在判据面的三读数

- **WHEN** 分别对「`path` 非空、未声明 `entry`」「`entry = "none"`」「`entry` 命中在盘文件」三元素跑一次全量检查
- **THEN** 依次为：一条 `apiEntryMissing`（warn）；零 `apiEntryMissing`；零 `apiEntryMissing`。三例的 `status` 均不被 `apiEntryMissing` 抬成 `errors`（warn 档）

#### Scenario: api = none 不再豁免入口判据（本变更核心）

- **WHEN** 构造一个 `api = none`、`path` 非空、未声明 `entry` 的元素
- **THEN** 它产一条 `apiEntryMissing`（warn）与一条 `docMissing`（warn），并按其资产事实任产 `apiUnexpected`；MUST NOT 出现「`api = none` ⇒ 入口判据整支跳过」的旧读数；给它写 `entry = "none"` 后该条消失（零 finding）

#### Scenario: 入口不可用不遮蔽实现段（原「entry 优先互斥」换面）

- **WHEN** 某 `api = declared` 元素无可用入口，schema 在案且 `properties` 声明了 2 个 op 而代码只导出 1 个
- **THEN** 恰两条：`apiEntryMissing`（ⓒ，warn）+ `apiMissing`（实现段 ②，`error` 档，点名缺的 op）；同元素不出现 `apiUndeclared`；入口债不再遮住实现债，反之亦然

#### Scenario: 并列段并列

- **WHEN** 某 `api = declared` 元素的派生 md 与 schema 都不在盘、入口未声明
- **THEN** 恰三条（`docMissing` + `schemaMissing` + `apiEntryMissing`）；把它写成 `entry = "none"` 后回到两条；同元素零 `apiMissing`（实现段短路）

#### Scenario: 实现段首错

- **WHEN** 某元素 schema 在盘、派生 md 也在盘，入口可用且 `properties` 声明了 2 个 op 而代码只导出 1 个
- **THEN** 只按实现段报首错（`apiMissing` 一条）；同元素不出现 `apiUndeclared`，也不出现 `apiEntryMissing`（入口可用）

#### Scenario: 接口未写即实现段短路

- **WHEN** 某 `api = declared` 元素的派生 md 在盘而 schema 不在盘（入口存在、代码有导出）
- **THEN** 该元素恰一条 `schemaMissing`，零 `apiMissing`（无声明集）

#### Scenario: none 支与 apiUnexpected 前置

- **WHEN** 构造两个 `api = none` 元素：一为派生目录里有 `<叶段>.schema.json` 且 md 不在盘；一为派生目录干净且 md 也不在盘；两者都声明 `entry = "none"`
- **THEN** 前者两条：`apiUnexpected`（`error`）+ `docMissing`（`warn`）；后者一条 `docMissing`；两者均零 `apiEntryMissing` / 零 `schemaMissing`

#### Scenario: 越界与重复在检查期不可达

- **WHEN** 构造 `entry` 落在 `path` 之外、或两元素声明同一 `entry` 的模型，调检查面
- **THEN** 模型在装载期即停摆（`entryOutsidePath` / `duplicatePath`），检查面不产出任何 `apiFindings`；判据面 MUST NOT 存在 `EntryProblem::OutsidePath` / `Duplicated` 两个分支（源码零命中）

#### Scenario: 全文零启用前置

- **WHEN** 在「无任何元素 schema 在盘」的冷启动根上跑一次全量检查
- **THEN** 全部 `path` 非空元素参与判据：每个 `api = declared` 元素各一条 `schemaMissing`（并各自按 md 在盘与否决定 `docMissing`），每个未声明 `entry` 的元素各一条 `apiEntryMissing`；MUST NOT 出现「`apiFindings = []` 因为接口面未启用」这一旧口径

#### Scenario: 声明集含 op reexport 键且正反可判

- **WHEN** 在同一个真实抽取夹具上分别跑两份契约：一份声明 op reexport 键 `ask_validate`（代码有 `pub use ask::validate as ask_validate;`）、一份声明 op `validate`（代码只有别名 `ask_validate`）
- **THEN** 前者零 `apiMissing`（op reexport 键进声明集且导出集有同名 `Function`）；后者恰一条 `apiMissing` 点名 `validate`（不按名撞运）；其它判据读数不变

### Requirement: error 档的修复路径唯一化

`apiMissing` 是「声明有、实现无」的 `error` 档判据（能阻断归档：`passed = errors 空 ∧ model.structuralErrors 空 ∧ error 档 apiFindings 空`）；`apiRelationMismatch` 是模型关系与目标导出面矛盾的 P1 `error` 档判据（修复在模型 `apis` / `types` 或目标接口导出面）。本条 SHALL 把「实现缺口怎么才能消失」写成唯一路径，使 `error` 档名副其实：

- **唯一合法修复 = 改代码追上契约**：`apiMissing` 的对象是「接口定义已声明而代码未兑现」。故其修复动作 SHALL 恰为「改实现（导出 / 实现体）使代码满足 `<叶段>.schema.json`」。该路径 MUST NOT 需要改契约、MUST NOT 需要改本能力的任何判据。`apiRelationMismatch` 的修复路径不同：在模型关系里改引公共导出名（或先在目标接口导出）——两者 MUST NOT 互相冒充。
- **出路文案按入口语言分派（判据结论不分叉）**：`apiMissing` 的出路句 SHALL 按 `paths::entry_language` 分派——Rust 入口给 `pub fn` / `impl <C>Protocol`，TypeScript 入口给 `export function` / `export const <f>: <F>` 与 class 声明 / class 表达式，入口语言未知给中性措辞。语言事实只此一处；finding kind、档位、首错序与求值口径 MUST NOT 随之变化。
- **改契约不再是修复路径**：实现相位对 `<archi_models_dir>/**` 的手改由**会话级相位锁**拒绝（锁面与拒串归 `desktop-write-protection`「会话级写入禁区（相位锁）」）⇒「改 schema 迎合代码」在结构上不可达。若实现方判定契约写错或不可实现，正确动作是 `backtrack` 回 `dev-design` 修订契约（或请用户改用架构页会话），此时该判据的消失属**契约变更的结果**，不属实现相位的修复动作。
- **判据面词汇**：`ArchiApiFindingKind` 十一值、`error` 档 = `apiMissing` + P1 六项（含 `apiRelationMismatch`）、`docMissing` 恒 `warn`、只抬 `warnings` 且不影响 `passed`、`status == errors ⟺ passed == false` 的不变量、报告并列槽位 `apiFindings`——逐字不改。签名判据（`apiSignatureMismatch`）退出词汇。
- **不得以「实现相位不能改契约」为由放松判据**：MUST NOT 把判据降档、MUST NOT 把 `error` 档移出 `passed`、MUST NOT 为「起草期生成的 `.i.rs` 在 implement 补齐之前编译不过」加白名单——`error` 档在 implement 期变红是**设计意图**（契约先行、实现跟上）。

#### Scenario: 实现未兑现时红且修复路径唯一

- **WHEN** 某元素 `api = declared`、schema 在盘并声明了 `foo`，代码未导出 `foo`，在 `implement/executor` 相位取报告
- **THEN** 报告含一条 `apiMissing`（`error` 档 ⇒ `status = errors` 且 `passed = false`）；该相位对 `<archi_dir>/models/**` 的 `write` / `edit` 被相位锁拒绝（取契约串）；删掉 schema 里的 `foo` 声明不会发生（被锁挡）——使判据转绿的唯一动作是代码导出 `foo`

#### Scenario: 契约确有错时走 backtrack 而非就地改

- **WHEN** 实现方发现 schema 声明的签名不可实现，先在 `implement` 相位尝试 `write` 该 `.schema.json`
- **THEN** 写入被拒绝（契约串给出三条出路）；处置路径为「停下说明冲突 → 用户决定 `backtrack` 回 `dev-design` 修订契约」；修订后重跑两相位，判据按新契约求值——判据面零新增 kind、零档位变化

#### Scenario: 判据面词汇与读数现状

- **WHEN** 审查 `ArchiApiFindingKind::ALL`、`error` 档成员、`category` 八值、`passed` 三合取与基线读数
- **THEN** `ALL` 恰十一值；`error` 档 = `apiMissing` + P1 六项；`apiRelationMismatch` 落 `relation`；`docMissing` 仍 `warn`、只抬 `warnings` 且不影响 `passed`；基线 `apiRelationMismatch` **299**、分母 49、`status = errors` / `passed = false`（存量迁移债，数据面 change 跟进）；`apiSignatureMismatch` 零命中

### Requirement: 透传条目退出 `apiMissing` 的类型面（判据读同一透传谓词）

`apiMissing` 的类型面 SHALL 只对**本地定义**求值：`$defs` 里的**透传条目**（带 `$ref` 且其余键 ⊆ 注记集）MUST NOT 进声明集——它在本文档没有定义，实现由目标元素承担；把它算进声明集会让每个父子接口恒报缺失（契约要求本模块导出、生成物却从不声明它）。

- **判据 SHALL 读同一谓词**：透传分类的唯一实现归 `desktop-archi-api`（定义在接口面，`apiMissing` 的类型面、`Contract` 投影与两个渲染器的分流共用它），本能力 MUST NOT 另写一份（例如「`$ref` 恰一键」这种局部判据——它会让「`$ref` + 注记」的条目重新掉回声明集）。
- **注记不改变分类**：`description` / `$comment` / `title` / `examples` / `x-common` 与 `$ref` 并存时，该条目仍是透传条目，`apiMissing` 的读数与不带注记时**逐字相同**（注记不是定义，也不是断言）。
- **判据面零新增**：`ArchiApiFindingKind` 十一值、`severity()` 二档、`category` 八值、declared 支四步首错序、`occurrences.line = 0` 口径逐字不变；本要求 MUST NOT 引入新 kind、新档位或新的求值顺序。
- **坏形态在装载期死**：`$ref` 与其他结构关键字并存的条目（本地别名、`$ref` + `type` 等）由装载期 `validate_schema` 判 `ApiError` 停摆，判据面结构上收不到——MUST NOT 为它们产出半真 `apiFindings`。

#### Scenario: 注记与 `$ref` 并存不产 `apiMissing`

- **WHEN** 某元素 schema 的 `$defs` 含一条透传条目 `{"$ref": "<子元素>.schema.json#/$defs/Y", "description": "Y 的透传"}`，代码侧本模块不导出 `Y`；随后把该条目的注记删掉再跑一次
- **THEN** 两次都零 `apiMissing`（`Y` 的实现归目标元素），且两次 `apiFindings` 读数逐字相同；`occurrences` 里零 `Y`

#### Scenario: 坏 `$ref` 形态在装载期停摆

- **WHEN** 某元素 schema 的 `$defs` 含 `{"$ref": "#/$defs/A"}`（本地别名）或 `{"$ref": "<外部串>", "type": "object"}`
- **THEN** 装载以 `ApiError` 停摆（文案点名本地别名 / 结构关键字），**整份报告不产出**（MUST NOT 跳过该元素继续判、MUST NOT 产出半真 `apiFindings`）


### Requirement: apiUndeclared 报出的名字去重

`apiUndeclared` 的未声明导出名列表 SHALL 按名字去重（`BTreeSet` 或排序后 `dedup`）：同一名字经多条路径 / 多个产物到达时只报一次，`Report / Report` MUST NOT 出现，应为 `Report`。

- **口径不变**：判据的触发条件（external 面 ∨ 伴生名）、档位（`warn`）、`category`（`contract`）、每元素至多一条、`occurrences` 聚合语义与 `severity()` 逐字不变；本要求只改「名字清单的呈现」——去重不改变「哪个名字未声明」的判定。
- **名字比较按字面**：去重键 = 符号名（`ApiSymbol.name`）字面；`owner` / `kind` / `file` 不参与（同名即同一未声明名）。
- **新基线口径**：D3 全 kind 物化后 `apiUndeclared` 会新增三条名（`Backend.Core.Archi` 的 `DiagnosticKind` 与 `Report`（两条同别名去重为一条）、`Backend.Core.Workflow` 的 `BootstrapProject`）——均为 `warn`（不抬 `passed`），按「接受并留痕」处理，实测计数写入 change `reports/`，MUST NOT 在实现期用 `ignore` 掩掉。

#### Scenario: 同名两处只报一次

- **WHEN** 某元素代码里有两个 external 符号同名（如 `drift/mod.rs` 与 `drift/report.rs` 各有一条 `pub use … as Report`），而 schema 未声明 `Report`
- **THEN** 该元素的 `apiUndeclared` 恰一条，`target` / `message` 的名字清单中 `Report` 恰出现一次（`Report / Report` 零命中）；把其中一个符号改名成另一未声明名后，清单出现 `Report / Renamed` 两个名字

### Requirement: apiMissing 出路句的 reexport 别名分支

`check.rs` `remedies` 的 Rust `missing_functions` 出路句 SHALL 追加一句：父模块可用 `pub use <mod>::<原> as <别名>;` 把子模块函数以别名纳入导出集（把「重导出点改名」从盲区变成可发现修复路径）。

- **分派不变**：出路句仍按 `paths::entry_language` 分派；Rust 分支的既有分句（`pub fn` / `impl <C>Protocol`）逐字保留，新句追加在既有分句之后；TypeScript 出口句不变（`export type { … as … }` 形态在 TS 侧已成立，无对应句）。
- **判据结论不分叉**：本要求只改文案——`apiMissing` 的 kind / 档位 / 求值 / 首错序、`ArchiApiFinding` 形状、词汇面零改动；`check_test.rs` 的文案断言同批随动。

#### Scenario: Rust 出路句含别名分支

- **WHEN** 对 Rust 入口的元素构造一条 `apiMissing`（契约声明的 op 在代码导出集里没有）
- **THEN** `message` 的出路句除 `pub fn` / `impl <C>Protocol` 外，另含 `pub use <mod>::<原> as <别名>;` 句；改为 TypeScript 入口时该句不出现（原有 TS 句逐字不变）

### Requirement: Rust `pub type` 进入导出集后的 `apiUndeclared` 读数口径

Rust 取数面落地 `pub type` 抽取（见 `desktop-archi-api`「Rust 取数面的类型别名抽取（`pub type`）」）后，`apiUndeclared` 的判定规则 SHALL 逐字不变（`External ∧ kind ≠ Function ∧ !type_only` 减去 `$defs` 键集与伴生名豁免），本节只登记两个读数后果与处置裁决：

- **`<F>` 豁免从预付票变生效**：生成物（`.i.rs`）的函数类型别名 `pub type <F> = fn(…) -> …;` 自本批起被抽成 `External` 符号（`kind = Type`）；其名等于 `naming::function_alias(op.id)`，与既有伴生名豁免（`<C>Protocol` / `<C>Constructor` / `<F>`，`companion_map` 同源）一致 ⇒ **零新报**。全仓两处接线（`Backend.Core.Archi` 的 9 名 / `Backend.Infra.ArchiRuntime` 的 `FileStem`）各与 schema 的 `properties` 键逐一对应 ⇒ 零新报、`apiMissing` 零变化。
- **手写别名新进入 `apiUndeclared`（接受留后）**：`Backend.Core.Orchestration.Port` 的 3 个 future 别名（`BoxTurnFuture` / `BoxToolFuture` / `BoxDiffFuture`）、`Backend.Core.Orchestration.State` 的 `NodeKey`、`Backend.Infra.AgentRuntime` 的 `ResumeTranscript` 均不在任何 schema 的 `$defs` / `properties` ⇒ 三个元素各新增一条 `apiUndeclared`（`warn` 档、P2、不进 `passed`；`Port` 一条含 3 名，按既有名字去重口径）。**处置已裁决：接受留后**——本批 MUST NOT 补 schema `$defs`、MUST NOT 加 `config.json` `ignore`，实测计数写入 change `reports/`。
- **判据面零改动**：`check.rs` 的判据求值 / 首错序 / 档位 / 词汇、`severity()`、`category` 八值、`apiUndeclared` 的名字去重与 `type_only` 来源排除逐字不变；本批 MUST NOT 新增判据、MUST NOT 新增 ignore 机制。

#### Scenario: 生成物 `<F>` 别名零新报

- **WHEN** 元素代码写 `#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;`（生成物含 `pub type IsIdentifier = fn(&str) -> bool;`）且 schema 以 `is_identifier` 声明同名 op
- **THEN** 该元素 `apiUndeclared` 零条目（`IsIdentifier` 被伴生名豁免吸收）；`apiMissing` 零条目；`status` / `passed` 不因本批变化

#### Scenario: 手写别名三条新 warn 接受留后

- **WHEN** 对含手写 `pub type` 的 `Backend.Core.Orchestration.Port` / `Backend.Core.Orchestration.State` / `Backend.Infra.AgentRuntime` 跑 `archi_drift` / `archi_check`
- **THEN** 三个元素各新增一条 `apiUndeclared`（`warn`、`category = contract`）：`Port` 的 `message` 名单恰含 `BoxTurnFuture` / `BoxToolFuture` / `BoxDiffFuture`（`occurrences` 聚合三处）、`State` 含 `NodeKey`、`AgentRuntime` 含 `ResumeTranscript`；`warn` 档不抬 `passed`；`config.json` 零新增 `ignore` 条目、三元素 schema 的 `$defs` 零新增键

#### Scenario: 判据面零改动

- **WHEN** 对照本批 `crates/core/archi/src/api/check.rs` 与 `crates/core/archi/src/drift/report.rs` 的判据求值面
- **THEN** `ArchiApiFindingKind` 十一值、`ApiFindingSeverity` 二值、`category` 八值、`apiUndeclared` 的名字去重与 `type_only` 排除零改写（行为差异只来自取数面多抽了 `pub type`）；`REPORT_VERSION = 3` 不变

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/drift/report.rs` | 判据词汇与报告槽位 | `ArchiApiFindingKind`（**十三值** + `ALL` + `as_str` + `severity()`）、`ApiFindingSeverity`（**三值** `Off` / `Warn` / `Error` + `ALL` + `as_str`）、`ArchiApiFinding { kind, category, element, target, message, occurrences }`、`ArchiDriftReport.api_findings`、`REPORT_VERSION = 3`（不递增，纳管口径入 `status` 推导）；`ApiMissing` 的 doc 语义收窄为「有约定无兑现」，`DocMissing` / `DocNotFound` / `ApiDocMissing` 的 doc 语义各自单成因（`ApiEntryMissing` 的四理由同值，MUST NOT 加第 14 值） |
| `crates/core/archi/src/api/mod.rs::enabled` | 启用判据（**收紧，行为变化**） | `enabled(root, elements) -> bool` = 任一 `path` 非空元素的入口文档载体在盘且 `DocFact::Present { has_api_fence: true }`；MUST NOT 退化为「递归任意 `*.md`」；判据与判据面同源（同一 `doc_facts` / 同一 fence 语言标常量），本能力**不另判一套**（`desktop-archi-contract-panel` 的 `enabled` 字段直接取它） |
| `crates/core/archi/src/api/mod.rs::gating_findings` | 纳管子集筛选单点 | 入选 = `element` 非空 ∧（declared：派生契约 md 在盘 / none：`doc` 已声明）；`docMissing` 两侧都不成立 ⇒ 永不纳管；`drift` 侧 MUST NOT 自行判文件存在性 |
| `crates/core/archi/src/api/mod.rs::load_contracts` | load 阶段事实装配 | `ApiSnapshot` 增 `doc_facts: BTreeMap<Fqn, DocFact>`（`Absent` / `Missing` / `Present { has_api_fence }`），每份 doc 只读一次即弃（不缓存全文）；`ApiCheckInput` 同批携入 |
| `crates/core/archi/src/api/contract.rs` | fence 语言标单点 | `FENCE_OP` / `FENCE_TYPES` 提 `pub(crate)`，供 `apiDocMissing` 与 `enabled` 复用；MUST NOT 抄第二份字面量 |
| `crates/core/archi/src/api/check.rs` | 十三判据单点求值 | `check(ApiCheckInput) -> Vec<ArchiApiFinding>`：**两支首错短路**（none 支 `apiUnexpected` → `docMissing` → `docNotFound`；declared 支 `docMissing` → `apiDocMissing` → `apiUnexpected` → `apiEntryMissing` → `apiMissing` → 一致性）+ **pair 锚点**（`nested → ref → shadowing`，MUST NOT 引用 `relations`）；`category_of` **七值**（+ `doc`）；`missing_contracts` 只剩形态②；`apiDocMissing` 只读 `input.doc_facts`（零读盘、零 `contract::parse`）；声明集（op **与 `$defs` 类型**）vs 导出集按 `face` 分流（op / class 成员要求值面、`$defs` 类型要求类型面）、签名归一比对、嵌套透传五项语义不变；出路文案按 `paths::entry_language` 分派；**已删** `has_generated`（`.i` 存在不再充当入口证据）；`$defs` 只读 `schema.json`；零第二份判定；**导出集单点**：导出集由 `extract::extract_element` 给出（TS 侧即入口导出闭包）⇒ `apiMissing` 只减不增、`apiUndeclared` 仍 `off`、`apiSignatureMismatch` 仍逐符号归一比对；判据面 MUST NOT 自行解析 re-export、MUST NOT 内联 owner 归属判断（那是取数面的单点） |
| `crates/core/archi/src/drift/mod.rs` | 报告装配单点 | `check()` 内调 `api::check` 装配 `api_findings`（与模型面并列）并取纳管子集传 `derive_status`；`derive_status` 在纳管子集上**分档**（任一 `Error` ⇒ `errors`）；`passed` 判据追加「error 档 `apiFindings` 空」；`status == errors ⟺ passed == false` 不变量保持 |
| `crates/core/archi/src/api/check_test.rs` | 判据语料（本变更：夹具落点换段） | 契约夹具由 `<archi_api_dir>/<分层目录…>/` 换到 `<archi_models_dir>/<分层目录…>/`，每条判据的正反例与断言值逐字不变； 十三判据正反例（三值新判据的用例全在既有 sidecar 内）/ entry 互斥（含 `Absent` 与四种 `Invalid` 理由各一条）/ 「`.i` 在盘但无入口仍报 ①」/ `api = none` + `entry` 有值零判据 / 签名归一 / 留白双向 / 交集 / 非直接子元素 / 跨 crate / 透传漂移 / `severity()` 与 `ALL` 逐值对拍；`function()` / `type_symbol()` 夹具补 `ApiSymbol.file`（形状适配，断言值零变化，不新增判据用例） |
| `crates/core/archi/tests/corpus/drift/**` + `tests/golden_test.rs` | 报告面语料 | 十六份金样随「首错短路 + 纳管分档」显式重录并逐份留痕成因；`corpus/drift/<case>/{contracts,models,repo}` + `expected/<case>.<mode>.json`；`DRIFT_CASES` 登记面即驱动表（未登记 / 目录不存在 / 缺 `apiFindings` 键三种失配皆红）；`api-mismatch` case 保持非空 `apiFindings`；golden 沿 `DESKTOP_GOLDEN_REWRITE=1` 显式重写 |
| `crates/core/archi/tests/vocabulary_test.rs` | 词汇对拍 | `ArchiApiFindingKind::ALL` 长度 **13** 与 `as_str` / `severity()` 逐值对拍；`WarningKind` / `DocKind` / `DocSource` 三组对拍删除；`SearchScope` 三值词面换 `doc` |
| `<change>/reports/archi/<timestamp>.json`（门禁留痕） | 运行时产物 | 报告由门禁进程写出并作移交留痕（`apiFindings` 长度 **36**、`status = clean`）；`reports/archi/` 不入库、不计入交付面、不作判红面（`??` 属预期） |

### API: `crates/core/archi/src/drift/mod.rs` + `src/api/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `api::gating_findings` | 改 | `(root, &[ArchiElement], &[ArchiApiFinding]) -> Vec<ArchiApiFinding>`：纳管子集筛选单点（口径由「契约文件在案」改为「入口文档承诺已成立」；`element = None` 落选） |
| `drift::check` | 改 | `api_findings` 装配后取纳管子集传给 `derive_status`；其余装配序与字段逐字不变 |
| `derive_status` | 改 | 纳管子集入参保留；新增 `errors` 分支（纳管子集含 `error` 档）；`warnings` 分支条件收为「纳管子集非空且其中无 `error` 档」；`skipped` / `noChanges` 的先后序与语义逐字不变 |
| `drift/report.rs` | 改 | `REPORT_VERSION` 2 → 3 与兼容说明；14 字段形状零改动 |

### Component: 呈现面（归 `desktop-archi-contract-panel`）

| 项 | 描述 |
|---|---|
| `views/architecture/components/dashboard/contract-panel.tsx` | 判据轴按 `category` 分组呈现同一份 `apiFindings`（零重算） |
| `views/architecture/components/model-info.tsx` | 按 `element === fqn` 过滤呈现本元素判据（零二次 invoke） |

### 模块增量：报告数与入口面读数随动（relation-api-dependency-check）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/**` | 十三判据求值（零改动） | 判据种类、两支首错序、`severity()`、`gating_findings` 与 `doc_facts` 三态逐字不变；`api = none` 元素退出入口判据的语义不变（新元素因此零 `apiEntryMissing`） |
| `crates/core/archi/src/drift/report.rs` | 报告（判据面零改动） | `apiFindings` 槽位、`ArchiApiFindingKind` 十三值、`severity()` 三档、`status` / `passed` 推导零改动；同文件内的 `ArchiDriftKind` +1 值（`undeclaredApi`）与 `ArchiObservationKind` 产出条件由 `desktop-archi-drift` 登记，**不属**本能力的零改动面 |
| 本能力基线表（spec 面） | 改 | 分母 48 → **49**、`docMissing` 38 → **39**（36 declared + 3 none）；历史链补两段并写明「44 / 43 早已陈旧」的成因，MUST NOT 让旧读数与新读数并排而无解释 |
| 本仓读数留痕（change `reports/`） | 新增 | 一次全量 `archi_drift` 的逐 `kind` 计数表（与基线表逐项相等）+ `git status` 显示 `reports/archi/` 未入库；MUST NOT 写入 crate 语料 |
| `crates/core/archi/tests/corpus/drift/**` + `tests/golden_test.rs` | 语料面（只加不改） | 既有 16 份快照逐字节不变；新增 `api-*` case（声明满 / 缺一项 / 多一项 / 未填 `apis`）各自登记进 `DRIFT_CASES`；`api-mismatch` 仍非空 `apiFindings` |
| 门禁留痕行（spec 面既有行） | 读数随动 | 「`apiFindings` 长度 **43**」→ **36**；`status = clean` 与「不入库 / 不作判红面」口径逐字保留 |

### 模块增量：判据词汇十值与纳管换锚（archi-agent-context-review）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/drift/report.rs` | 判据词汇单点 | `ArchiApiFindingKind` 十值 + `ALL: [Self; 10]`；`as_str` 十词；`severity()` 的 `error` 恰 `ApiMissing` / `ApiSignatureMismatch`、`off` 恰 `ApiUndeclared`、其余七项 `warn`；`category` 七值（`doc` 只剩 `doc_missing`）；`ArchiApiFinding` 形状逐字不变 |
| `crates/core/archi/src/api/check.rs` | 十判据单点求值 | `ApiCheckInput.doc_facts` → `doc_present: bool`（派生 md 是否存在）；`none` 支 2 步、`declared` 支 4 步（③ 判派生 md；schema 不在盘 ⇒ ⑤⑥ 零对象、不产判据）+ pair 锚点三条；删三支与 `FENCE_*` 依赖；`enabled` 输入沿用（判据面零 fence 知识） |
| `crates/core/archi/src/api/mod.rs` | 纳管子集单点 | `gating_findings(root, elements, findings)`：入选 = `element` 非空 ∧ `api = declared` ∧ `<叶段>.schema.json` 在盘（**文档在盘与否零参与**）；`findings` 装配入口零第二份判定 |
| `crates/core/archi/src/drift/mod.rs` | 报告装配 | `api_findings` 经 `api::findings` 单点；`derive_status` 分档逐字不变；`REPORT_VERSION = 3` 不变 |
| `crates/core/archi/src/drift/{report,mod}_test.rs` + `api/check_test.rs` | 判据语料 | 十值三方对拍（长度 10）；`category` 七值无空组；`error` 恰两项；两支首错与 pair 锚点；纳管 = `declared` ∧ schema 在盘；`status == errors ⟺ passed == false`；三值离场反向断言 |
| `crates/core/archi/tests/golden_test.rs` + `tests/corpus/drift/**` | 报告面语料 | `DRIFT_CASES` 登记面零改动（语料自足、不读本仓资产）；金样按十值词汇与新首错序重写（`DESKTOP_GOLDEN_REWRITE=1` + 人工确认）；`api-mismatch` case 仍非空 |
| `packages/desktop/src-tauri/src/bindings/mod_test.rs` 与 `src/types/generated/**` | 线面随动 | `ArchiApiFindingKind` 联合三值离场、十值在场；`DTO_TYPES` 清单零增删（枚举不是 DTO 类型）；`bindings:export` 幂等 |

### Function: `crates/core/archi/src/api/mod.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `gating_findings` | 改（判据换锚） | 入选 = `element` 非空 ∧ `api = declared` ∧ schema 在盘；`api = none` 分支与 `carrier_path` 依赖删除 |
| `findings` / `enabled` | 改（输入换面） | 由 `load_contracts` 装配的 schema 事实派生启用；fence 判定随 `doc_facts` 收窄删除 |

### API: 报告与工具响应（形状零变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiDriftReport.apiFindings` | 零形状变化 | 条目形状与排序不变；`kind` 取值面收为十值 |
| `archi_drift` 的 `byKind` 计数 | 随词汇收窄 | 键集合由十三变十；`counts.api` 三档计数语义不变 |
| `archi_api(action = "check")` | 零形状变化 | 仍回三类差异 + `byCategory` 计数 + 逐条判据；`byCategory` 键集合不变（七组） |

### 模块增量：构造器判据射程收窄到模块级（archi-api-constructor-static-members）

主基线既有行逐字沿用；本变更受影响模块如下：

### Function: `crates/core/archi/src/api/check.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `constructor_declared` | 改（文案 / 口径） | 仍从 `contract.ops`（模块级 `properties` 投影）里找首个构造器名；文案由「构造器由生成器的 `$defs` 条目自动产出」改为「零字段 `object` 自动产 `new()`、类型级构造走 `$defs.<T>.x-constructor`」；零新增参数、零新增调用点 |
| `check` 两支求值序 / `category_of` / 其余九条判据 | 零改动 | `api = none` 支两步、`api = declared` 支四步、pair 锚点序、`category` 七值逐字不变 |

### API: 判据词汇与报告面

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiApiFindingKind` | 零改动 | 仍十值、`ALL: [Self; 10]`、`as_str` / `severity()` 逐值不变；`category` 分组不变（`constructor` 仍归 `apiConstructorDeclared`） |
| `ArchiApiFinding` / `ArchiDriftReport.api_findings` / `REPORT_VERSION` | 零改动 | 条目形状与报告槽位逐字不变（本变更只改一个值的**语义口径**，不改形状与桶） |
| 纳管口径（`gating_findings` / `derive_status` / `passed`） | 零改动 | `docMissing` 恒 `warn` 且不纳管；`apiConstructorDeclared` 的档位与纳管面逐字不变 |
| `bindings.ts` / `bindings.zod.ts` | 零改动 | 零枚举成员变化 ⇒ `bindings:export` 零 diff |

### CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|---|---|---|
| `crates/core/archi/src/drift/**` | 零改动 | 报告装配与状态推导逐字不变 |
| 契约面板 / 画布（`desktop-archi-contract-panel` / `desktop-archi-canvas`） | 零改动 | chip 按数据聚合，`constructor` 组仍非空；零 UI 变化 |
| `tests/corpus/drift/**` 金样 | 零改动 | 在案语料零 `x-class` / 零新键 ⇒ `apiFindings` 条数与构成不变（落地时以实测复核） |

### 模块增量：error 档修复路径唯一化（archi-generator-access-gap）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Function: 判据面（零改动）

| 项 | 描述 |
|---|---|
| `crates/core/archi/src/api/**` 的判据求值 / 档位 / 报告结构 | 零改动：本 requirement 只约束「修复动作」，不改判据实现 |
| `crates/infra/archi/src/**` 的 runner 与 `passed` 折算 | 零改动：`passed` 三合取逐字不变 |

#### Component: 纪律面

| 项 | 描述 |
|---|---|
| `crates/core/workflow/src/prompts/implementation-generator.md` | 纪律反转的载体（不改契约 + 两条出路），断言归 `desktop-phase-prompts` |
| `crates/infra/agent/src/sdk/protect/reason.rs` | 契约串给出三条出路（落位归 `desktop-write-protection`） |

### 模块增量：透传条目谓词单点化（defs-entry-key-closure-gate）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/check.rs` | `apiMissing` 的类型面排除 | 别名谓词**更名并改判据**：由「`$ref` 是唯一键」改为「含 `$ref` ∧ 其余键 ⊆ 注记集」——注记与 `$ref` 并存的条目从此被判为**透传**，不再进 `declared_types` ⇒ 不再产生 `apiMissing`。谓词本体与注记集切片的持有处归 `desktop-archi-api`（落点建议 `contract.rs`，零新增依赖边），本能力只消费；判据两支首错序、`category_of`、`severity()`、`ALL` 长度、`gating_findings` 与 `passed` 推导逐字不变 |
| `crates/core/archi/src/api/check_test.rs` | 判据语料 | 别名六形态边界用例按新判据改判（注记 + `$ref` ⇒ 透传；结构关键字 + `$ref` ⇒ 非透传，且该形态在装载期即被拒——判据面收不到）；源码自证用例的计数锚（定义 1 处 + 调用 3 处）随更名与新消费点**重算**，MUST NOT 以放宽计数或删断言代替 |

### API: 判据与报告面（零改动）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiApiFindingKind` / `ALL` / `as_str` / `severity()` | 证据词表随判据变化 | 仍十一值；`error` 档 = `apiMissing` + P1 六项（含 `apiRelationMismatch`，签名判据退役），`apiUndeclared` 恒 `warn`，其余四项 `warn` |
| 两支求值序 / pair 锚点 / `category_of` | 零改动 | none 支 2 步、declared 支 4 步（`docMissing` → `apiEntryMissing` → `apiMissing` → 一致性）、pair 锚点 `nested → ref → shadowing` 逐字不变 |
| `apiFindings` 读数与纳管口径 | 零改动 | 本仓在盘 13 份 schema **零 `$ref` 条目** ⇒ 读数逐字不变（基线 35 条 `docMissing`）；纳管 = `declared` ∧ schema 在盘，逐字不变 |
| DTO / IPC / `bindings` | 零改动 | 零新 kind、零字段 ⇒ `bindings:export` 幂等 |

### 模块增量：基线读数与两处函数删除（archi-assets-phase-responsibility）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/drift/report.rs` | 判据词汇与档位 | `ArchiApiFindingKind`（**十一值** + `ALL: [Self; 11]` + `as_str` + `category_of`）；`ApiFindingSeverity`（**二值** `Warn` / `Error`）；`severity(kind, element_has_code)` 派生函数（**不再有**三值常量表）；`ArchiApiFinding { kind, category, element, target, message, occurrences }` 逐字不变 |
| `crates/core/archi/src/api/check.rs` | 判据单点求值 | 资产段（`schemaMissing` / `docMissing` 并列）+ 实现段（`apiEntryMissing` → `apiMissing` / 一致性，首错）+ pair 锚点；`api = none` 支（`apiUnexpected` → `docMissing`）；`schemaMissing` 新建；`apiUndeclared` 转 `warn`；零 `enabled` 前置；P3 的 `warn` 降级读 `scan.unresolved` |
| `crates/core/archi/src/edit/warnings.rs` | 写面档位同源（`contract_severity` 的取值来源） | `contract_severity(kind)` 改调 `report::severity(kind, true)`——写面只报 `docMissing`（P4）与 `apiUnexpected`（P1），任一元素事实都得同一档；`EditWarning` 的 `kind` / `severity` 词面不变 |
| `crates/core/archi/src/api/mod.rs` | 装配单点 | `enabled` **删除**；`gating_findings` **删除**；`findings` 输入不再分桶（全元素一次求值） |
| `crates/core/archi/src/api/check_test.rs` | 判据语料 | 十一判据正反例（新用例落既有 sidecar，**MUST NOT 新增 `api/**` 文件**）；资产段并列 / 实现段首错；**P3 契约家族**（`apiMissing` / `apiSignatureMismatch`）两档（元素事实 + `unresolved` 降级）；`apiUndeclared` 转 `warn` 读数；`enabled` 相关用例删除。漂移侧 ①/①ᵃ（`unfulfilledDeclaration` / `unusedDeclaration`）的档位语料归 `desktop-archi-drift`（`drift/mod_test.rs`），本文件 MUST NOT 重复 |
| `crates/core/archi/src/drift/report_test.rs` | 档位语料（契约侧） | `severity(kind, element_has_code)` 逐值对拍（P1 恒 `error` / P2 恒 `warn` / P3 随元素事实两档 / P4 恒 `warn` / `apiEntryMissing` 恒 `warn`）；`ApiFindingSeverity` 二值（`Off` 零命中）；`ALL` 长度 11；drift 侧的词汇与 ①/①ᵃ 档位语料归 `desktop-archi-drift`（两侧互不重复） |
| `crates/core/archi/tests/corpus/drift/**` + `tests/golden_test.rs` | 报告面语料 | 金样随 `version 4` / 十一值 / 单支求值显式重写（`DESKTOP_GOLDEN_REWRITE=1` + 人工确认）；`api-mismatch` case 仍非空 `apiFindings`；`DRIFT_CASES` 登记面零改动 |

主基线「契约判据的验证语料与报告数基线」的**三项性质、历史链、语料守护、末行归零前提**逐字沿用；本变更只改读数与两处函数面：

| 项 | 变化 | 描述 |
|---|---|---|
| 基线读数（spec 面） | **重测替换** | 分母 **48**（`path` 非空元素）= 13（文档 + 接口都在盘）+ 33（`api = declared` 而接口定义缺）+ 2（`api = none`）；`docMissing` **35**（48 − 13）、`schemaMissing` **33**（新建，46 `api = declared` − 13 在盘）、`apiUndeclared` **12**（13 份 schema 在盘、12 个元素各一条——声明集完整者零条；每元素至多一条）、`apiEntryMissing` / `apiMissing` / `apiSignatureMismatch` / `apiUnexpected` / 其余各 0，`apiFindings` 合计 **80**；**`status = warnings`、`passed = true`**（存量无 `error` 档）。旧口径的两条断言作废：「`apiFindings = []` 因为接口面未启用」与「`docMissing` 38 条且永不纳管」 |
| 读数留痕 | **新增** | 一次全量 `archi_drift` 的逐 `kind` 计数表写进 change `reports/`（与基线表逐项相等）+ `git status` 显示 `reports/archi/` 未入库；MUST NOT 写入 crate 语料，MUST NOT 在断言里硬编码历史值 |
| `api::enabled` | **删除** | 判据面与 `archi_api check` 都不再有「接口面是否启用」这一层；`enabled` 的三条后果（冷启动态判据 / 本仓读数为 true / 与判据面同源）随函数消失，冷启动态由 `schemaMissing` 读数表达 |
| `api::gating_findings` | **删除** | 纳管子集退役后零调用点；`drift/mod.rs` 的 `derive_status` 直接吃全量 `apiFindings` |
| `ApiFindingSeverity::ALL` | **长度 3 → 2** | `Off` 退役；`as_str` 词面不变（`warn` / `error`） |
| 首错顺序的论证 | **改口** | 基线「优先级由『原则 4 先于原则 3』决定」保留；新增「资产段两项并列」的论证（两份资产两个对象，短路会让另一方隐身），并删去「`docMissing` 是 `apiMissing` 的可达性上界」这一旧推论（`error` 档现在要求元素有代码，上界改由元素事实承担） |

### 模块增量：`api = none` 豁免删除与入口三态（archi-model-path-entry）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/check.rs` | 判据单点（本变更 −1 分支、+1 并列项） | 删除 `match element.api { ApiStatus::None => continue }` 对入口判据的豁免；`apiEntryMissing` 由实现段 ② 提升为并列段 ⓒ（`entry_state` 的三态映射：`Undeclared` / `Invalid` ⇒ 一条 warn，`Disabled` ⇒ 零条）；`entry_missing_message` 按三态重写（`Undeclared` 去掉「补约定入口」措辞）；`EntryProblem` 恰两值（`Malformed` / `NotOnDisk`） |
| `crates/core/archi/src/api/paths.rs` | 入口三态（见 `desktop-archi-api`） | `EntryState::Absent(EntryAbsence)`；`EntryProblem` 两值；`entry_state` 只读显式 `entry` |
| `crates/core/archi/src/graph.rs` | 装载期停摆（见 `desktop-archi-model`） | `entryOutsidePath` / `duplicatePath`：检查期不可达的两条判据在此断 |
| `crates/infra/agent/src/sdk/archi_tool.rs`（`archi_api` 描述） | 描述面随动 | 「冷启动 ⇒ 每个 `api = declared` 元素一条 `schemaMissing`」句保留；补「`api = none` 不再豁免入口判据、无入口请写 `entry = "none"`」一句 |

### API: 判据面（零新 kind、零档位变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiApiFindingKind` | 零改动 | 仍十一值；`apiEntryMissing` 的触发面扩到 `api = none` 元素，词面与档位（warn）不变 |
| `ArchiApiFinding.category` | 零改动 | 仍七组；`apiEntryMissing` 仍归 `entry` 组 |
| `EntryProblem` | 4 → 2 | `Malformed` / `NotOnDisk`；`OutsidePath` / `Duplicated` 零命中 |
| 求值顺序 | 一处分段换位 | `apiEntryMissing` 由实现段 ② 提升为并列段 ⓒ；实现段编号 ②③④ 随之（`apiMissing` / 一致性 / `apiUnexpected`） |
| 判据面读数 | 变化 | 本仓 `apiEntryMissing` 由 0 → **41**（全 warn、不纳管）；`status` = `warnings`（41 条 `warn` 叠加存量 92 条 `warn`）、`passed` = `true` |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 报告结构 / `status` / `passed` | 三合取形状与五值推导逐字不变；`warn` 不抬 `passed`，非空 `apiFindings` 按推导序必抬 `warnings`，MUST NOT 写成 `clean` |
| 前端契约面板 | 判据 chips 与计数零改动；`entry` 组的条目数变化属报告读数 |
| 生成物与绑定 | 零 DTO 变化 ⇒ 本 delta 不需要 `bindings:export` |

### 模块增量：导出类型轴与语言分派出路（ts-export-face）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/check.rs` | 判据单点（种类存在性 + 语言分派出路） | op / class 成员按 `kind + name` 判存在（不按 `face` 分叉）；public class 成员按 `symbol.owner` + 名字匹配；`apiUndeclared` 排除 `type_only` 来源；`relation_mismatches` 判名字是否在目标 `public_surface`（`properties` 键）——未导出 / 缺席一律报，公共导出名可进任一清单；`missing_contracts` 收 `Language`，出路文案经 `remedies(language, …)` 分派 |
| `crates/core/archi/src/api/paths.rs` | 入口语言单点 | `entry_language(&EntryState) -> Language`：`Resolved` / `Invalid(Malformed/NotOnDisk)` 按声明值扩展名判，`Absent` → `Unknown` |
| `crates/core/archi/src/api/check_test.rs` | 判据语料 | 同 kind 不看面满足类型存在性（kind 错位仍缺失）；type-only class 成员满足存在性；TS function / class 出路文案；入口语言未知的中性出路；`ApiSymbol` 夹具补 `type_only` |

### 模块增量：Rust reexport 别名物化与 op reexport 契约词汇（rust-reexport-alias-materialization）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/api/check.rs` | 判据单点求值（本变更：射程、去重、文案） | `cross_file_refs` 扩到 `properties` 层外部 `$ref`（`$defs` 层照旧）；`ref_problem` 末段加类别判（op 指针要求目标 `public_surface[referenced] == ExportKind::Function`）；`undeclared` 名字清单去重（`BTreeSet` / 排序后 `dedup`）；`remedies` 的 Rust `missing_functions` 出路句追加 `pub use <mod>::<原> as <别名>;` 句；判据两支首错序、`category_of`、`severity()` 消费面、`ALL` 长度、`apiRelationMismatch` / `apiMissing` / `apiUndeclared` 的判定语义零改动 |
| `crates/core/archi/src/drift/report.rs` | 判据词汇（零改动） | `ArchiApiFindingKind` 仍十一值、`ALL: [Self; 11]`、`as_str` / `severity(kind, element_has_code)` / `category_of` 八值逐字不变；`ApiRefMissing` 的 `doc` 语义描述随射程补一句（词面、档位、桶不变） |

### 模块增量：Rust 类型别名进入导出集后的判据读数（archi-rust-type-alias-extraction）

涉及模块：`Backend.Core.Archi`（`api/check.rs` 判据面零改动；`apiUndeclared` 消费面不变）、`Backend.Core.Orchestration.Port` / `Backend.Core.Orchestration.State` / `Backend.Infra.AgentRuntime`（判据读数各新增一条 `apiUndeclared` warn，代码 / 契约 / 模型零改动）；其余模块零改动。

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/core/archi/src/api/check.rs` | 判据单点求值（零改动） | `apiUndeclared` 判定（`External` ∧ `kind ≠ Function` ∧ `!type_only` − `$defs` 键集 ∪ 伴生名豁免）、`severity()`、`category` 八值、两支首错序与名字去重逐字不变；输出变化只来自取数面多抽 `pub type` |
| `crates/core/archi/src/api/naming.rs` | 伴生名映射（零改动） | `companion_map` 的 `<F>` 豁免（`function_alias(op.id)`；构造器除外）自本批起吸收 `.i.rs` 的函数类型别名 |
| `crates/core/archi/src/drift/report.rs` | 判据词汇（零改动） | `ArchiApiFindingKind` 十一值、`ApiFindingSeverity` 二值、`REPORT_VERSION = 3` 不变 |
| 本能力基线表（spec 面） | 不改写 | 历史快照不逐次回写；本批新读数（3 条 `apiUndeclared`、5 个名字）记入 change `reports/` |
| `crates/core/archi/src/api/check_test.rs` | 判据语料（零改动） | 判据正反例与断言值逐字不变（本批零新判据、零档位变化） |

### API: 判据与报告面（零改动）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiApiFinding` / `apiFindings` / `byCategory` | 零形状变化 | `apiUndeclared` 三条新条目（warn、`category = contract`、每元素至多一条）随报告照常出线 |
| `archi_check` / `archi_drift` | 零判据变化 | 判据求值、档位与 `passed` 推导零改动；`apiUndeclared` 恒 `warn`，不进 `passed` |
| `config.json` / 三元素 `.schema.json` | 零改动 | MUST NOT 为三条新 warn 加 `ignore`、MUST NOT 补 `$defs` 消红 |

### CLI / Component: 零改动面

| 项 | 变化 | 描述 |
|---|---|---|
| CLI / IPC 命令面 | 零改动 | 无新命令、无出参形状变化 |
| 契约面板 / 画布 | 零改动 | 判据按既有 `category` 呈现，`apiUndeclared` 新条目自动出线、无前端改动 |
