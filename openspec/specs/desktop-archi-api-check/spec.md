# desktop-archi-api-check Specification

## Purpose

定义契约判据面：`ArchiApiFindingKind` 十一值封闭词汇与开放 `category`（八值含 `doc`，`doc` 只剩 `docMissing`）、并列段 + 实现段的十一判据求值顺序、判据级二值档位由判据语义类别与元素事实派生（`gate` 字段已退役；`error` = P1 六项恒有 + `apiMissing` 随元素有代码）、报告并列槽位 `apiFindings`（全部条目参与 `status`，其中 `error` 档进 `passed`），以及判据的验证语料与报告数基线（分母 49；`apiRelationMismatch` 299 条存量迁移债 ⇒ `status = errors`）。

## Requirements

### Requirement: 判据级档位由类别与元素事实派生

（元素 `gate` 字段已退役——判据面的档位唯一来源是 `severity(principle, element_fact)`，模型字段里没有任何一项能改变它。）

十二判据的档位 SHALL 由**判据语义类别（四原则）与元素事实**派生（`severity(kind, element_has_code) -> ApiFindingSeverity`），MUST NOT 引入配置项、环境变量或命令行 flag：

| 原则 | 判据 | 元素有代码 | 元素无代码 |
|---|---|---|---|
| **P1 结构 / 自相矛盾** | `apiShadowing` / `apiNestedCrossCrate` / `apiRelationMismatch` / `apiUnexpected` / **`protocolForeignDep`** / **`protocolUndeclaredDep`** | `error` | `error` |
| **P2 有实现无声明** | `apiUndeclared` | `warn` | `warn` |
| **P3 声明有、实现无** | **`apiUnfulfilled`**（旧 `apiMissing` 改名） | **`error`** | `warn`（「未激活」） |
| **P4 声明有、资产无** | `docMissing` / **`apiMissing`**（新占位，旧 `schemaMissing` 腾出） | `warn` | `warn` |
| 判不了 / 软性继承 | `apiEntryMissing` / **`protocolUnlinked`** | `warn` | `warn` |

- **`error` 档成员**：判据面 = P1 六项（恒 `error`，含两条协议红线闸）+ `apiUnfulfilled`（元素有代码时；无代码降 `warn`「未激活」）；漂移条目另有 ① 家族的 `unfulfilledDeclaration` / `unusedDeclaration`（档位推导同源同函数）。**结构性安全网仍在**：P3 的 `error` 只在「元素有代码」时成立——新模块 / 预留元素恒 `warn`。
- **新两闸归 Contradiction**：`protocolForeignDep` / `protocolUndeclaredDep` 是红线机械面（协议 `use` / `import` 指向非协议文件 / 用到 relation 名单外的名字），恒 `error`；**`protocolUnlinked` 按 warn 档**（软性继承缺失是债读数，不是缺陷）。
- **新增一条降档**：`protocolUnlinked` 同 `apiEntryMissing` 归「判不了 / 软性继承」——名字面仍由 `apiUnfulfilled` / `apiUndeclared` 判，`warn` 档不阻断 `passed`。
- **元素事实的判据 SHALL 单点**：`element_has_code` = 元素 `path` 下存在至少一个源文件（与扫描面同源：`walk_source_files` + 既有归属逻辑）。两条 MUST NOT 逐字不变：MUST NOT 用 `entry` 可解析；MUST NOT 包含「能编过」。
- **「判不了」的降级信号**：P3 判据的取数面仍是 under-approx；引用方文件命中 `scan.unresolved[]` ⇒ 该条降 `warn` 并在 `message` 点名命中的 file / message。
- **`ApiFindingSeverity` 二值（`Warn` / `Error`）**：逐字不变（`Off` 已退役）。
- **零运行时开关**：判据档位无配置键、无环境变量、无 flag；模型里没有任何能改档位的字段。
- **`warn` 报告即迁移 backlog**：`docMissing` / `apiMissing`（新）/ `protocolUnlinked` 的条数即「还差多少份资产 / 链接」，每消一条减一，可单调验证。

#### Scenario: 模型无 gate 字段而判据照报

- **WHEN** 合成语料中存在若干无可用入口元素
- **THEN** 每个无可用入口元素各产一条 `apiEntryMissing`（判据级 `warn`）

#### Scenario: 零运行时开关

- **WHEN** 审查判据档位的来源
- **THEN** 唯一来源是 `severity(kind, element_has_code)`；无配置键、无环境变量、无命令行 flag、无模型字段可改档位；`ApiFindingSeverity` 恰二值（`Warn` / `Error`），`Off` 零命中

#### Scenario: 元素事实的两档（P3）

- **WHEN** 同一份模型里两个元素各声明一个协议 op 而代码中不存在：`A` 的 `path` 下有源文件、`B` 的 `path` 指向空目录（新模块预留）
- **THEN** `A` 得一条 `apiUnfulfilled`（`error` 档）⇒ `status = errors`、`passed = false`；`B` 得一条 `apiUnfulfilled`（`warn` 档、`message` 含「未激活」）⇒ 只把 `status` 抬到 `warnings`，`passed` 仍 `true`

#### Scenario: 档位只由类别与元素事实决定

- **WHEN** 对同一模型改写某元素的无关键（如 `summary`）后重跑检查
- **THEN** `apiFindings` 的条数、`kind`、档位与 `status` / `passed` 逐字相同——`severity()` 的入参只有判据类别与元素事实

#### Scenario: 不可判降级

- **WHEN** 某元素协议声明 `foo`、代码未导出 `foo`，而该元素的引用方文件命中 `scan.unresolved[]`（宏生成 `mod`）
- **THEN** 该条落 `warn`（`message` 点名 `unresolved` 的 file 与 message），`passed` 不因它变假；去掉该 `unresolved` 后同一条转 `error`

#### Scenario: 完备性判据转 warn

- **WHEN** 某元素 schema 在盘、声明了 2 个 op，代码额外导出 3 个未声明 op
- **THEN** 产出 1 条 `apiUndeclared`（`warn` 档，`occurrences` 聚合三处），`status = warnings`、`passed = true`；同一元素第二次运行读数相同

#### Scenario: 两新闸恒 error 而软性继承恒 warn

- **WHEN** 构造三条判据各一条：`protocolForeignDep`、`protocolUndeclaredDep`、`protocolUnlinked`
- **THEN** 前两条恒 `error`（元素有代码 / 无代码皆同）；第三条恒 `warn`（不进 `passed`）；`status` 由 `error` 档决定

### Requirement: 报告并列槽位 apiFindings

`ArchiDriftReport` SHALL 保留**并列**字段 `api_findings: Vec<ArchiApiFinding>`（线格式 `apiFindings`），MUST NOT 与 `errors` / `warnings` 混装：

- **全部 `apiFindings` 条目参与 `status`**：任一 `error` 档 ⇒ `status = errors`；全为 `warn` 且有条目 ⇒ `status = warnings`；空 ⇒ 不抬状态。
- **`passed` 判据（形状不变）**：

  ```text
  passed = errors 空 ∧ model.structuralErrors 空 ∧ error 档 apiFindings 空
  ```

  三个合取项逐字保留；`error` 档成员随词表换面（P1 六项 + `apiUnfulfilled` 有代码 + ① 家族 `unfulfilledDeclaration` / `unusedDeclaration`）。`warn` 档条目（含 `docMissing` / 新 `apiMissing` / `apiUndeclared` / `apiEntryMissing` / **`protocolUnlinked`**）MUST NOT 影响 `passed`。
  - **不变量**：`status == errors ⟺ passed == false` SHALL 恒成立。
- **`derive_status` 分档**：逐字不变（`warnings` 分支在 `apiFindings` 非空且无 `error` 档时成立；`errors` 分支含结构错或 `apiFindings` 含 `error` 档）。
- **聚合与稳定序**：`apiFindings` SHALL 按 `(kind, element, target)` 稳定排序（同 `kind` 内按元素 FQN 字典序），命中点复用 `occurrences` 聚合。
- **词汇组表述校准**：报告自带封闭词汇仍三组（`status` / 漂移条目 `kind` / 契约判据 `kind`）；**`ArchiApiFindingKind` 为十二值**（旧十一值 − 2 + 3）。
- **判定单源**：`api_findings` 的装配 SHALL 在 `crates/core/archi/src/drift/mod.rs` 的 `check()` 内单点完成（调 `api::findings`）；命令面（`archi_drift`）与门禁面（`LocalArchiCheck`）产出 SHALL 逐字段相等（除 `timestamp` / `change` 与落盘路径）。
- **呈现面**：`apiFindings` SHALL 经架构页左栏「契约」视图与右栏「警告」分段（元素判据 `Alert`）呈现（`desktop-archi-contract-panel`），两处 MUST NOT 重算判据、MUST NOT 对同一报告二次 invoke。
- **`REPORT_VERSION` 4 / `version 5`（当前 `5`）**：本条登记报告的契约判据槽位随既有版本（字段面零增删；**判据词表换代不改报告字段面**）。

#### Scenario: 稳定序与聚合

- **WHEN** 同一元素协议声明 3 个 op 而代码全都未导出，另有两个元素各命中一条新 `apiMissing`（i 文件不在盘）
- **THEN** `apiUnfulfilled` 恰一条（`occurrences` 含 3 项），`apiMissing` 各元素一条；整体排序为 `(kind, element, target)` 稳定序，两次运行逐字相同

#### Scenario: 命令面与门禁面同源

- **WHEN** 以同一 root 分别经 `archi_drift` 命令与门禁 runner 触发检查
- **THEN** 两份报告的 `apiFindings` / `status` / `passed` 逐字段相等（含排序、`category` 与档位）

#### Scenario: 存量资产债只抬黄灯

- **WHEN** 报告含 `docMissing` + 新 `apiMissing` + `protocolUnlinked`（全 `warn`）、`errors` 为空且无结构错
- **THEN** `status = warnings`、`passed = true`；MUST NOT 把 `status` 抬成 `errors`、MUST NOT 阻断门禁

#### Scenario: P3 的 error 档进 status 与 passed

- **WHEN** 报告含 1 条 `apiUnfulfilled`（该元素协议在案、`path` 下有源文件）、`errors` 为空且无结构错
- **THEN** `status = errors`、门禁步 `passed = false`（不变量保持）；把该元素 `path` 指向空目录（元素无代码）后同一条降 `warn` ⇒ `status = warnings`、`passed = true`

#### Scenario: 纳管退役的双向对拍

- **WHEN** 对同一份报告分别取 `status`、`passed` 与 `apiFindings` 的档位分布
- **THEN** 「含 `error` 档」⟺`status = errors`⟺`passed = false` 三向同真同假；两次运行逐字相同；源码内零 `gating_findings` 符号

### Requirement: 契约判据的验证语料与报告数基线

契约判据的正确性 SHALL 以**报告数逐项对拍**验证（存量债务即验证语料），并 SHALL 有语料守护：

- **基线表不是常量**：本变更换代判据词表（11 → 12 值、改名 2、退役 2、新增 3），**基线表按实现期实测重录**（写进 change `reports/` 与 `reports/baseline/`），表本身 MUST NOT 写进断言；断言只锚定「实现期留痕的实测表与报告逐项相等」。
- **读数预期（不是验收目标）**：本仓过度期为 `status = warnings` / `passed = true`——全部 `error` 档为零（`apiRelationMismatch` 存量 24 条在 `suppressed` 中以 `ignore` 豁免仍有部分生效，按实现期实测），`docMissing` / 新 `apiMissing` / `apiEntryMissing` / `protocolUnlinked`（未接线 23 元素各 1 条 S1）为 `warn` 档；旧 `schemaMissing` 读数（21）归零（schema 不再被读）。
- **判定口径**：报告数与基线表**逐项相等**即「检查能正确提示」。多于基线 = 假阳，少于基线 = 假阴，两者都是检查器缺陷——MUST NOT 以「报告少就是代码干净」自我解释；必须**逐 `kind` 对**。
- **基线须显式留痕**：数字写入 change 报告（`reports/`）与实现期实测对照；数字变更 SHALL 在报告内说明成因，MUST NOT 直接在代码里改期望数。
- **语料守护（两层，各有 owner，本变更不新开 `api/**` 文件）**：① **判定面逐判据用例**由 `crates/core/archi/src/api/**` 的既有 sidecar 用例承担（十二值各自正反例、两支互斥与首错、pair 锚点、协议抽取双集合、命名闸）；② **crate 级报告面语料**沿既有 `tests/corpus/drift/` + `tests/golden_test.rs` 的 `DRIFT_CASES` 登记面驱动，快照为 `expected/<case>.<mode>.json`；既有 `.schema.json` 夹具 SHALL 改为「协议 i 文件在盘 / 缺席」两态；旧 schema 语料随 schema 退役清理（不得留双读）；golden 更新只经 `DESKTOP_GOLDEN_REWRITE=1` 显式重写并人工确认。
- **语料覆盖的已知缺口（就地留痕）**：判定面用例不新增 sidecar 文件（撞既有计数断言）；兜底两层——crate 级 `corpus/drift/` 金样与本仓实测留痕。
- **MUST NOT 把本仓模型与资产塞进 crate 语料**逐字沿用；`reports/archi/` 是门禁运行时产物（不入库、不作判红面）。
- **新 case 未登记即红**：新增 `corpus/drift/<case>/` 却未登记 `DRIFT_CASES`、或登记了 case 目录不存在、或旧金样未重写而缺 `apiFindings` 键 ⇒ 三种情形各报红并点名该 case。

#### Scenario: 报告数与基线表逐项相等

- **WHEN** 以本仓根跑一次全量检查并统计 `apiFindings` 按 `kind` 的分布
- **THEN** 分布与实现期写入 `reports/` 的实测表逐项相等（含 `docMissing` / `apiMissing` / `apiEntryMissing` / `protocolUnlinked` 的条目数）；`schemaMissing` 零命中；`status = warnings` / `passed = true`（或实测表声明的值）

#### Scenario: 假阳与假阴都可辨

- **WHEN** 人为让某「协议文件缺失」的元素漏报 `apiMissing`（假阴），或让某协议文件已在盘的元素也被判 `apiMissing`（假阳）
- **THEN** 前者使该桶少一、后者使该桶多一；两种偏离都判为检查器缺陷，MUST NOT 更新基线表放行

#### Scenario: 旧 schema 读数的归零是预期

- **WHEN** 对照改动前后的 `apiFindings` 逐 `kind` 比对
- **THEN** 旧 `schemaMissing` 桶归零（schema 不再被读）、旧 `apiMissing` 桶按改名归到 `apiUnfulfilled`、`apiRefMissing` / `apiConstructorDeclared` 桶归零；新增 `protocolUnlinked`（23 元素）与两条协议闸（实测为准）；每条变化在 change 报告内说明成因

#### Scenario: sidecar 计数不变与新 case 守卫

- **WHEN** 运行既有「零第二套判据语料目录」用例与 `DRIFT_CASES` 驱动面
- **THEN** `crates/core/archi/src/api/**` 的 sidecar 计数与改动前相同；新增 case 未登记 / case 目录缺失 / 旧金样缺键三种情形各报红

### Requirement: 契约判据词汇封闭十一值与开放分类

契约判据 SHALL 归入**平行封闭枚举** `ArchiApiFindingKind`（**本变更扩为十二值**，线格式 camelCase），MUST NOT 并入既有 `ArchiDriftKind`：

| 枚举值 | 线格式词 | 语义 | 类别 |
|---|---|---|---|
| `ApiEntryMissing` | `apiEntryMissing` | **该元素没有可用入口**：`entry` 未声明（`Absent(Undeclared)`）**或**判为不可用（`Invalid(_)`）——越界与同入口已在装载期 `outsidePath` / `duplicatePath`，检查期不可达 | `entry` |
| `ApiUnexpected` | `apiUnexpected` | 留白被违反（**单形态**）：`api = "none"` 而派生协议地址上 **i 文件在盘** | `entry` |
| **`ApiUnfulfilled`** | **`apiUnfulfilled`** | **有约定无兑现**（旧 `apiMissing` 改名）：协议声明集声明的 op / 类型在实现导出集里不存在 | `contract` |
| `ApiUndeclared` | `apiUndeclared` | 实现有 external 面但协议未声明（**唯一完备性判据**，只报非 Function；`warn`） | `contract` |
| `ApiRelationMismatch` | `apiRelationMismatch` | 关系 `apis` / `types` 的名字不在目标元素**协议公共面**（`trait Ops` 方法 / `pub` 类型 / 协议 reexport）——未导出 / 内部定义 / 协议里完全缺席都算；目标无协议地址（`api = none` / `path` 空 / 派生不出）跳过不报 | `relation` |
| `ApiShadowing` | `apiShadowing` | 父协议与子元素协议**声明的类型名集**交集非空 | `reexport` |
| `ApiNestedCrossCrate` | `apiNestedCrossCrate` | 嵌套元素父子分属不同 crate（读 `path`，与协议无关） | `nesting` |
| **`ProtocolForeignDep`** | **`protocolForeignDep`** | **红线 R1a**：协议文件的 `use` / `import` 指向**非协议文件**（实现文件） | `protocol` |
| **`ProtocolUndeclaredDep`** | **`protocolUndeclaredDep`** | **红线 R1b**：协议 `use` 到的 `(目标元素, 名字)` 不在 relation 的 `apis ∪ types` 里 | `protocol` |
| **`ProtocolUnlinked`** | **`protocolUnlinked`** | **软性继承缺失**（S1 use/import · S2 见证 · S3 构造面认领），`message` 点名缺哪条链接与期望落点文件 | `protocol` |
| `DocMissing` | `docMissing` | **文档未就位**（单成因）：派生的 `<archi_models_dir>/<分层目录…>/<叶段>.md` 不在盘 | `doc` |
| **`ApiMissing`** | **`apiMissing`** | **协议未就位**（**新占词位**，旧 `schemaMissing` 腾出）：应有协议地址（`api` 显式或 `entry` 派生）而 i 文件不在盘；`api = "none"` 无协议面期望 ⇒ 零本值 | `api` |

- **两条判据退役（D20）**：`apiConstructorDeclared`（对象是 `x-constructor` 词汇——A 形态无 class 词汇）与 `apiRefMissing`（`$ref` 三条跨元素约束被编译器 + 红线两闸全覆盖）在枚举、`ALL`、`as_str`、`category_of`、豁免键表、语料内零命中。
- **改名两条（D9）**：旧 `apiMissing`（有约定无兑现）→ **`apiUnfulfilled`**；旧 `schemaMissing` 腾出的词位由 **`apiMissing`**（协议未就位）占据；`apiUnexpected` 文案改（「你说尚未定义，但 i 文件在盘」）；`as_str` / `ALL` 同序换名。
- **`category` SHALL 仍为开放值集字符串（MUST NOT 设枚举、MUST NOT 设 `ALL`）**，取值集**仍八组**（删 `constructor`、增 `protocol`、`schema` 改名 `api`）：`entry`（`apiEntryMissing` / `apiUnexpected`）/ `contract`（`apiUnfulfilled` / `apiUndeclared`）/ `relation`（`apiRelationMismatch`）/ `reexport`（`apiShadowing`）/ `nesting`（`apiNestedCrossCrate`）/ **`protocol`（`protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked`）** / `doc`（`docMissing`）/ **`api`（`apiMissing`）**。八组各至少一个成员。
- **`ALL` 与 `as_str` / `severity` 三方对拍**：`ArchiApiFindingKind::ALL: [Self; 12]` SHALL 与 `as_str` 逐值对拍、与 `severity(kind, _)` 取值面相容；新增变体未补入 `ALL` 即测试红；`ALL` 长度恰 12。
- **条目形状**：`ArchiApiFinding { kind, category, element, target, message, occurrences }` 逐字不变。
- **射程声明**：`protocolForeignDep` / `protocolUndeclaredDep` 的射程 = **TOML 收录集内的 i 文件**（`api::format::protocol_addresses(root)` 单点，与 `archi_api_format` 共用）；盘上其他 `*.i.*`（历史手写、实验性、别的工具链产出）一律不判、零 finding（不靠语言分档豁免，靠射程天然排除）。
- **`protocolUnlinked`** 元素锚点、逐元素至多一条、同词分指（`message` 点明缺哪条链接），warn 档。
- **`apiMissing` 的三条边界（防与留白混淆）**：① 协议地址可派生且 i 文件在盘（声明集可空）⇒ 零判据；② 文件缺 ⇒ 本值一条；③ 协议文件在盘但语法 / 命名装不上（绕过写闸）⇒ 仍是 `ApiError` **停摆**（整份报告不产出），MUST NOT 产出半真 `apiFindings`。
- **`docMissing` 与 `apiMissing` 各自独立成条**：同一元素可同时报两条（两份资产的独立缺口），MUST NOT 互相遮蔽、MUST NOT 合并为一条。
- **`apiUnexpected` 保留并改判据对象**：从「`api = none` 而 schema 在盘」改「`api = none` 而 **i 文件**在盘」（P1、恒 `error`）；旧 schema 在盘不再是本判据的输入。

#### Scenario: 与既有漂移词汇互不混用

- **WHEN** 审查 `ArchiApiFindingKind` 与 `ArchiDriftKind` / `ArchiCheckStatus`
- **THEN** 三组词汇各自单点定义、互不复用；`ArchiDriftKind::ALL` 为十值

#### Scenario: 十二值词汇三方对拍

- **WHEN** 遍历 `ArchiApiFindingKind::ALL`、`as_str` 与 `severity(kind, _)`
- **THEN** 十二项一一对应、线格式词唯一且与语料词一致；从 `ALL` 删掉一项或新增变体未补 `ALL` 时测试红；`ALL` 长度恰 12；`apiConstructorDeclared` / `apiRefMissing` 零命中

#### Scenario: schemaMissing 词位腾让与新 apiMissing

- **WHEN** 三个 `path` 非空元素：一为 `api` 省略且 `entry` 可用而协议文件在盘（声明集为空）、一为同条件但协议文件不在盘、一为 `api = "none"`
- **THEN** 前者零判据（合法空协议）；中者恰一条 `apiMissing`（`category = api`，`warn`）；后者零 `apiMissing`

#### Scenario: category 八组无空组

- **WHEN** 遍历十二判据值并取 `category_of`
- **THEN** 八组各自至少一个成员（`entry` / `contract` / `relation` / `reexport` / `nesting` / `protocol` 三成员 / `doc` / `api`）；无 `constructor`、无 `schema` 组、无空串、无空组；无第九值

#### Scenario: 两条退役判据不再有生产者

- **WHEN** 构造旧场景：schema 已退役后的模型里 `properties.new` 与跨元素 `$ref` 均已不存在；给某元素写协议 `use crate::other::api_gen::Foo;` 且 relation 未列
- **THEN** `apiConstructorDeclared` / `apiRefMissing` 零条目；该 `use` 判 `protocolUndeclaredDep`（不判 `apiRefMissing`）；类型目标不在盘 / 不存在由编译器报错（已接线 2 份），判据面不补第二份

#### Scenario: 射程排除收录集外的 i 文件

- **WHEN** 盘上有一份不在 TOML 收录集的 `legacy.i.ts`，其中 3 条 `import type` 指向实现文件；另有收录集内的协议文件同样写 `import type` 指向实现文件
- **THEN** 前者零 `protocolForeignDep`（射程外）；后者恰一条 `protocolForeignDep`（error）

### Requirement: 十一判据的定义与求值互斥顺序

**(本变更为「十二判据」：删 `apiRefMissing` / `apiConstructorDeclared`、增 `protocol` 组三值、改名两条；求值顺序与并列 / 首错两段结构保留。)**

检查 SHALL 对每个 **`path` 非空**的元素求值，顺序固定、分两段——**并列段（不短路）+ 实现段（单支首错）**：

```text
并列段（两份资产判据 + 一条入口判据；三步并列、各报一条、互不遮蔽）
  ⓐ apiMissing（新） 协议地址可派生（api 显式或 entry 派生）且 i 文件不在盘
                     （api = "none" 无期望；派生不出 ⇒ 静默）
  ⓑ docMissing       派生 `<叶段>.md` 不在盘
  ⓒ apiEntryMissing  entry_state = Absent(Undeclared) / Invalid(_)

实现段（单支首错；协议不在盘则相应步骤无对象）
  ① 协议文件不在盘 ⇒ 实现段短路（无声明集可判；MUST NOT 报 apiUnfulfilled）
  ② apiUnfulfilled  协议声明集声明 op / 类型 / 公共 class 成员而实现导出集里没有
                     （存在性按 `kind + name`；type-only 面收窄后同 kind 仍算实现）
  ③ apiUnexpected   `api = "none"` 而派生地址上 i 文件在盘（P1）

pair 锚点（不进元素循环，与元素锚点并列、互不挤占）
  ⓐ apiNestedCrossCrate → ⓑ apiShadowing → ⓒ apiRelationMismatch
      → ⓓ protocolForeignDep → ⓔ protocolUndeclaredDep
  （protocol 两闸的射程 = TOML 收录集内的 i 文件；两闸与元素锚点互不遮蔽）
```

- **软性继承 `protocolUnlinked`（元素锚点、warn）**：与 `apiEntryMissing` 同层（并列段之后、不进实现段首错）；逐元素至多一条，同词分指（S1 / S2 / S3）；`message` 点名缺失链接与期望落点文件。
- **`api = "none"` 元素的求值链**：`apiUnexpected`（`api = none` 而 i 文件在盘）→ `docMissing` → `apiEntryMissing`；MUST NOT 报 `apiUnfulfilled` / `apiMissing`（无协议面期望）。
- **`apiEntryMissing` 的触发面 = 所有 `path` 非空元素**：`entry = "none"` 产零 finding；`api = none` 元素不豁免。
- **`EntryProblem` 恰两值**：`Malformed`（形态非法）与 `NotOnDisk`（存在判据）；`OutsidePath` / `Duplicated` 已搬装载期为 `DiagnosticKind::OutsidePath` / `duplicatePath`——检查期必须看不到那样的图，MUST NOT 在判据面保留第二份探测。
- **并列段并列的理由不变**：`docMissing` 与 `apiMissing`（新）是两个对象的两份缺口，短路任一方都会让另一方的债结构性隐身；`apiEntryMissing` 同列不互遮。
- **实现段单支首错**：同一元素在该段内只产一条（② 优先于 ③）——同一个对象的同一类缺口进阶。`apiEntryMissing` 仍 MUST NOT 收紧为 `error`。
- **③ 的位置**：`apiUnexpected` 与文档 / 协议是否在盘无关，恒 `error`；在 `api = none` 支内排第一。
- **ⓒ 的判定 SHALL 单点取自 `paths::entry_state`**：`Resolved` ⇒ 零条；`Absent(Undeclared)` / `Invalid(_)` ⇒ 一条 `apiEntryMissing`；`Absent(Disabled)` ⇒ 零条。
- **② 的声明集 / 导出集口径**：声明集 = **协议声明集**（`trait Ops` 方法 / `pub` 类型 / `pub use` reexport；TS `export declare` / `interface` / `type` / `export type {…} from`）；导出集 = **实现导出集**（元素边界内的 `external` 代码导出，**排除协议文件**；TS 经入口导出闭包可达，见 `desktop-archi-api`）。记号逐字沿用：名字比较按字面（MUST NOT 跨语言大小写转换或驼峰归一）；TestOnly 符号不计入实现存在性；签名 / 成员完整性归编译器（已接线 2 份）与 `apiUnfulfilled` 存在性判据。
- **`apiUndeclared` 只读协议声明集**，MUST NOT 并读 markdown；协议声明的伴生 / 内部符号不算未声明导出（`type_only` 来源排除逐字沿用）；`apiUndeclared` 仍只报**非 Function** 符号。
- **`apiRelationMismatch` 的取值域**：目标元素协议公共面（`trait Ops` 方法 / `pub` 类型 / 协议 reexport），目标无协议地址则跳过不报，留白面照报；公共导出名可进 `apis` 或 `types` 任一清单（消费侧种类判据不变）。
- **pair 锚点的形状不变**；pair 锚点 MUST NOT 引用 `Model.relations`（`protocolForeignDep` / `protocolUndeclaredDep` 例外——它们本就以 `use` 事实 + relation 名单为输入：`protocolUndeclaredDep` 读 `apis ∪ types`，`protocolForeignDep` 只看目标是否协议文件）。
- **零第二份判定**：十二判据 SHALL 只有一处实现（`crates/core/archi/src/api/check.rs`），命令面与门禁面 MUST NOT 各写一份。
- **零启用前置**：判据面 MUST NOT 有「接口面是否启用」这一层——全部 `path` 非空元素恒参与判据。

#### Scenario: 协议声明 op 而代码无

- **WHEN** 元素协议在案、入口存在，`trait Ops` 声明 `parse` 与 `all_conclusions` 两个 op，实现只有 `parse`
- **THEN** 报一条 `apiUnfulfilled`，点名 `all_conclusions`；同元素不再出第二条实现段判据（首错）

#### Scenario: class 成员 / 签名归编译器

- **WHEN** 协议声明 class `Widget`（构造 / 静态 / 方法）与 function `parse`，实现分别写 `impl WidgetProtocol for Widget` 与 `pub fn parse`，签名故意与协议不一致
- **THEN** 判据面零 `apiUnfulfilled`（存在性成立）且零签名判据；签名不符由编译器报 E0061 / E0308；脚本 MUST NOT 归一化比较签名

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

- **WHEN** 某元素派生 md 与协议 i 文件都不在盘、入口未声明
- **THEN** 恰三条（`docMissing` + `apiMissing` + `apiEntryMissing`）；把 `entry` 写成 `"none"` 后回到两条（`api` 省略且无 entry ⇒ 派生不出 ⇒ `apiMissing` 也消失）

#### Scenario: 实现段首错

- **WHEN** 某元素 schema 在盘、派生 md 也在盘，入口可用且 `properties` 声明了 2 个 op 而代码只导出 1 个
- **THEN** 只按实现段报首错（`apiMissing` 一条）；同元素不出现 `apiUndeclared`，也不出现 `apiEntryMissing`（入口可用）

#### Scenario: 协议未在盘即实现段短路

- **WHEN** 某元素 `api` 省略且 `entry` 可用、派生 md 在盘而协议 i 文件不在盘（入口存在、代码有导出）
- **THEN** 该元素恰一条 `apiMissing`（新），零 `apiUnfulfilled`（无声明集）

#### Scenario: api = none 的求值链与 i 文件在盘

- **WHEN** 两个 `api = "none"` 元素：一为派生目录里有协议 i 文件且 md 不在盘；一为派生目录干净且 md 也不在盘；两者都声明 `entry = "none"`
- **THEN** 前者两条：`apiUnexpected`（`error`）+ `docMissing`（`warn`）；后者一条 `docMissing`；两者均零 `apiEntryMissing` / 零 `apiMissing`

#### Scenario: 越界与重复在检查期不可达

- **WHEN** 构造 `entry` 或 `api` 落在 `path` 之外、或两元素声明同一 `entry` / 同一 `api` 的模型，调检查面
- **THEN** 模型在装载期即停摆（`outsidePath` / `duplicatePath`），检查面不产出任何 `apiFindings`；判据面 MUST NOT 存在第二份越界 / 重复探测分支

#### Scenario: 全文零启用前置

- **WHEN** 在「无任何元素 schema 在盘」的冷启动根上跑一次全量检查
- **THEN** 全部 `path` 非空元素参与判据：每个 `api = declared` 元素各一条 `schemaMissing`（并各自按 md 在盘与否决定 `docMissing`），每个未声明 `entry` 的元素各一条 `apiEntryMissing`；MUST NOT 出现「`apiFindings = []` 因为接口面未启用」这一旧口径

#### Scenario: 声明集含协议 reexport 且正反可判

- **WHEN** 在同一个真实抽取夹具上分别跑两份协议：一份 `pub use ask::api_gen::validate;`（协议 reexport，relation 声明 `validate`）、一份协议只声明 `validate` 而实现只有别名 `ask_validate`
- **THEN** 前者零 `apiUnfulfilled`（reexport 进声明集且导出集有同名 `Function`）；后者恰一条 `apiUnfulfilled` 点名 `validate`

#### Scenario: protocol 两闸与元素锚点互不遮蔽

- **WHEN** 某元素同时缺 `impl Ops for ()` 见证（S2）且其协议 `use` 了一个未在 relation 声明的名字
- **THEN** 恰两条：`protocolUnlinked`（元素锚点，warn）与 `protocolUndeclaredDep`（pair 锚点，error）；两条互不挤占、互不遮蔽

### Requirement: error 档的修复路径唯一化

`apiUnfulfilled`（旧 `apiMissing` 改名）是「声明有、实现无」的 `error` 档判据（能阻断归档：`passed = errors 空 ∧ model.structuralErrors 空 ∧ error 档 apiFindings 空`）；`apiRelationMismatch` 与两条协议红线闸是 P1 `error` 档判据（修复在模型关系 / 协议文件写法）。本条 SHALL 把「实现缺口怎么才能消失」写成唯一路径，使 `error` 档名副其实：

- **唯一合法修复 = 改代码追上协议**：`apiUnfulfilled` 的对象是「协议已声明而代码未兑现」。修复动作 SHALL 恰为「改实现（导出 / 实现体 / 见证）使代码满足协议文件」。该路径 MUST NOT 需要改协议、MUST NOT 需要改本能力的任何判据。`apiRelationMismatch` 的修复路径不同（改模型关系里的名字或先在目标协议导出）；`protocolForeignDep` 的修复是改协议 `use`（指向别的元素的协议文件或 std / 外部类型库）；`protocolUndeclaredDep` 的修复是把名字补进 relation 的 `apis ∪ types`（或删掉该 `use`）。四者 MUST NOT 互相冒充。
- **出路文案按入口语言分派（判据结论不分叉）**：`apiUnfulfilled` 的出路句 SHALL 按 `paths::entry_language` 分派——Rust 入口给 `pub fn` / `impl Ops for ()` 见证 / 接线；TypeScript 入口给 `export function` / `export const` / `satisfies typeof apiGen.x`；入口语言未知给中性措辞。
- **改协议不再是修复路径**：实现相位对协议文件的修改不受 `<archi_dir>/models/**` 相位锁机械保护（协议随入口在源目录，见风险）——纪律由 prompt / 写闸命名面承担；若实现方判定协议写错或不可实现，正确动作是 `backtrack` 回 dev-design 修订协议（或请用户改用架构页会话）。
- **判据面词汇**：`ArchiApiFindingKind` 十二值、`error` 档 = `apiUnfulfilled`（有代码）+ P1 六项（含两协议闸与 `apiRelationMismatch`）、`docMissing` / 新 `apiMissing` / `protocolUnlinked` 恒 `warn` 只抬 `warnings` 且不影响 `passed`、`status == errors ⟺ passed == false` 的不变量、报告并列槽位 `apiFindings`——逐字不改。签名判据（`apiSignatureMismatch`）仍不在词汇。
- **不得以「实现相位不能改契约」为由放松判据**：MUST NOT 把判据降档、MUST NOT 把 `error` 档移出 `passed`、MUST NOT 为「协议手写在前、实现跟上在后」加白名单——`error` 档在 implement 期变红是**设计意图**（协议先行、实现跟上）。

#### Scenario: 实现未兑现时红且修复路径唯一

- **WHEN** 某元素协议在盘并声明了 `foo`，实现未导出 `foo`，在 `implement/executor` 相位取报告
- **THEN** 报告含一条 `apiUnfulfilled`（`error` 档 ⇒ `status = errors` 且 `passed = false`）；使判据转绿的唯一动作是代码导出 `foo`（或补齐 `trait Ops` 默认体转发与空 `impl Ops for ()` 见证）

#### Scenario: 契约确有错时走 backtrack 而非就地改

- **WHEN** 实现方发现协议声明的签名不可实现
- **THEN** 处置路径为「停下说明冲突 → 用户决定 `backtrack` 回 dev-design 修订协议」；修订后重跑两相位，判据按新协议求值——判据面零新增 kind、零档位变化

#### Scenario: 判据面词汇与读数现状

- **WHEN** 审查 `ArchiApiFindingKind::ALL`、`error` 档成员、`category` 八组、`passed` 三合取
- **THEN** `ALL` 恰十二值；`error` 档 = `apiUnfulfilled`（有代码）+ P1 六项（`apiShadowing` / `apiNestedCrossCrate` / `apiRelationMismatch` / `apiUnexpected` / `protocolForeignDep` / `protocolUndeclaredDep`）；`protocolUnlinked` / `docMissing` / 新 `apiMissing` 恒 `warn`；`apiSignatureMismatch` 零命中

### Requirement: apiUndeclared 报出的名字去重

`apiUndeclared` 的未声明导出名列表 SHALL 按名字去重（`BTreeSet` 或排序后 `dedup`）：同一名字经多条路径 / 多个产物到达时只报一次，`Report / Report` MUST NOT 出现，应为 `Report`。

- **口径不变**：判据的触发条件（external 面 ∨ 伴生名）、档位（`warn`）、`category`（`contract`）、每元素至多一条、`occurrences` 聚合语义与 `severity()` 逐字不变；本要求只改「名字清单的呈现」——去重不改变「哪个名字未声明」的判定。
- **名字比较按字面**：去重键 = 符号名（`ApiSymbol.name`）字面；`owner` / `kind` / `file` 不参与（同名即同一未声明名）。
- **新基线口径**：D3 全 kind 物化后 `apiUndeclared` 会新增三条名（`Backend.Core.Archi` 的 `DiagnosticKind` 与 `Report`（两条同别名去重为一条）、`Backend.Core.Workflow` 的 `BootstrapProject`）——均为 `warn`（不抬 `passed`），按「接受并留痕」处理，实测计数写入 change `reports/`，MUST NOT 在实现期用 `ignore` 掩掉。

#### Scenario: 同名两处只报一次

- **WHEN** 某元素代码里有两个 external 符号同名（如 `drift/mod.rs` 与 `drift/report.rs` 各有一条 `pub use … as Report`），而 schema 未声明 `Report`
- **THEN** 该元素的 `apiUndeclared` 恰一条，`target` / `message` 的名字清单中 `Report` 恰出现一次（`Report / Report` 零命中）；把其中一个符号改名成另一未声明名后，清单出现 `Report / Renamed` 两个名字

### Requirement: apiMissing 出路句的 reexport 别名分支

**(本变更为 `apiUnfulfilled` 的出路句：op 别名分支退役，改指协议 reexport 与见证；判据名按词表换面为 `apiUnfulfilled`。)**

`check.rs` `remedies` 的 `apiUnfulfilled` 出路句 SHALL 保留 Rust 侧 `pub fn` / 见证 / 接线指路，MUST NOT 再引用 schema 词汇（`impl <C>Protocol` / `$defs` / `x-function`）：

- **分派不变**：出路句仍按 `paths::entry_language` 分派；Rust 分支给 `pub fn <op>`（或 `trait Ops` 默认体转发 + 空 `impl Ops for ()` 见证）/ `#[path] mod api_gen` 接线；TypeScript 分支给 `export function` / `export const` / `satisfies typeof apiGen.x`；入口语言未知给中性措辞。
- **别名分支退役**：旧句 `pub use <mod>::<原> as <别名>;` 的对象是旧 `$ref` op reexport 契约词汇（已 REMOVED）；新出路句 MUST NOT 再教 agent 写协议别名（原生取向 = 不写）。
- **判据结论不分叉**：本要求只改文案——`apiUnfulfilled` 的 kind / 档位 / 求值 / 首错序、`ArchiApiFinding` 形状、词汇面零改动；`check_test.rs` 的文案断言同批随动。

#### Scenario: Rust 出路句含原生指路且零旧词

- **WHEN** 对 Rust 入口的元素构造一条 `apiUnfulfilled`（协议声明的 op 在实现导出集里没有）
- **THEN** `message` 的出路句含 `pub fn` 与 `impl Ops for ()` 见证 / 接线指路；`<C>Protocol` / `$defs` / `x-function` / `as <别名>` 零命中；改为 TypeScript 入口时出 TS 句（`export function` / `satisfies typeof apiGen.x`）

### Requirement: Rust `pub type` 进入导出集后的 `apiUndeclared` 读数口径

**(本变更为「协议 reexport / 类型别名进入声明面后的 `apiUndeclared` 读数」：因协议文件不再进实现导出集，旧生成物 `<F>` 别名豁免失去对象。)**

Rust 取数面仍抽 `pub type`（`External ∧ kind ≠ Type 系` 仍计入实现导出集）；`apiUndeclared` 的判定规则 SHALL 逐字不变（`External ∧ kind ≠ Function ∧ !type_only` 减去协议声明集与豁免名），本节只登记读数后果与处置裁决：

- **协议文件不进实现导出集**：协议里的 `pub type`（含旧生成物形态 `pub type <F> = fn(…)`）MUST NOT 被抽成实现导出符号；`<F>` 伴生名豁免**随生成器退役**（无对象），不再是读数口径的一部分。
- **实现侧手写 `pub type` 仍报**：`Port` 的 future 别名、`State` 的 `NodeKey` 等手写类型别名若不在协议声明里 ⇒ 该元素 `apiUndeclared`（`warn`、P2、不进 `passed`）；处置为「按需在协议里补声明（`pub type` 或 `struct`/`enum`）或接受为内部实现细节」——**本批不补数据**，实测计数写入 change `reports/`。
- **判据面零改动**：`check.rs` 的判据求值 / 首错序 / 档位 / 词汇、`severity()`、`category` 八组、`apiUndeclared` 的名字去重与 `type_only` 来源排除逐字不变；本批 MUST NOT 新增判据、MUST NOT 新增 ignore 机制。

#### Scenario: 实现侧手写别名仍按旧口径报

- **WHEN** 对含手写 `pub type BoxToolFuture = …;` 的实现文件跑 `archi_drift` / `archi_check`，该名不在协议声明里
- **THEN** 该元素新增一条 `apiUndeclared`（`warn`、`category = contract`），名字按既有去重口径列一次；`warn` 档不抬 `passed`；`config.json` 零新增 `ignore`、协议零新增声明（本批不补数据）

#### Scenario: 协议里的 `pub type` 不自证

- **WHEN** 元素协议写 `pub type RunId = String;` 与 `trait Ops { fn new_run_id() -> String { super::new_run_id() } }`，实现只导出 `new_run_id`
- **THEN** 实现导出集不含 `RunId`（协议排除）；`apiUndeclared` 零条目；协议声明集含 `RunId` 作为 type

### Requirement: 协议红线两闸与软性继承判据（`protocol` 组）

判据面 SHALL 新增 `category = protocol` 组（三成员：`protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked`），并 SHALL 由 `api::format::protocol_addresses(root)` 单点界定其射程：

- **`protocolForeignDep`**（error，pair 锚点）：协议文件的 `use` / `import` 指向**非协议文件**（实现文件）——R1a 的机械面；目标须是「TOML 收录集内的协议文件」或 std / 外部类型库；判据输入 = `scan` 读 `.i.*` 得到的依赖事实 + 收录集。
- **`protocolUndeclaredDep`**（error，pair 锚点）：协议 `use` 到的 `(目标元素, 名字)` 不在 relation 的 `apis ∪ types` 里——R1b 的机械面（手写名单 = oracle，D11）；目标元素由协议地址反查。
- **`protocolUnlinked`**（warn，元素锚点、逐元素至多一条、同词分指）：软性继承三条链接——S1 `use` / import（含 Rust 入口接线 `#[path] mod api_gen;`）、S2 见证（`impl Ops for ()` / `impl <C>Protocol for <C>` / `satisfies typeof apiGen.x`）、S3 TS class 构造面认领（`typeof apiGen.X`）；`message` 点明缺哪条链接与期望落点文件。
- **射程 = 仅 TOML 收录集内的 i 文件**（与 `archi_api_format` 共用 `protocol_addresses(root)` 单点，MUST NOT 各算一份）；盘上其他 `*.i.*` 一律不判、零 finding（关掉「TS 侧 R1a 是否豁免」悬案：不靠语言分档豁免，靠射程天然排除）。
- **不进元素级首错链**：两闸落 pair 面（与 `apiShadowing` 同层）；`protocolUnlinked` 落并列段之后的元素锚点层，不进实现段首错序。
- **档位**：两闸 `error`（Contradiction，进 `passed`）；`protocolUnlinked` `warn`（不进 `passed`）。
- **词汇面**：三者入 `ArchiApiFindingKind::ALL`（12 值）、`as_str`、`category_of`（`protocol` 组三成员）、`severity`（两闸 `error` / 软性 `warn`）、`api_fix_scope`（`protocolForeignDep` → `Api`；`protocolUndeclaredDep` → `RelationApis`；`protocolUnlinked` → `Api`）、看护配置 `checks` 封闭集（21 → 22）。
- **零第二套实现**：两闸的依赖事实来自 `scan` 读 `.i.*`（`scan` 不再跳过协议文件），`protocolUnlinked` 的证据来自协议声明集（见证 / 链接）与接线事实；MUST NOT 在判据面另写一份词法扫描。

#### Scenario: 红线两闸正反例各一

- **WHEN** 收录集内的协议文件分别写 `use crate::run::walker::walk_run;`（实现文件）与 `use crate::state::api_gen::ChangeRunStatus;`（别元素协议，relation 未列该名）
- **THEN** 前者一条 `protocolForeignDep`（error，点名目标）；后者一条 `protocolUndeclaredDep`（error，点名 `(目标元素, 名字)`）；把 `ChangeRunStatus` 补进 `types` 后第二条消失

#### Scenario: 收录集外零 finding

- **WHEN** 盘上一份不属任何元素 `api` 地址的 `legacy.i.ts` 有 190 条 `import type` 指向实现文件
- **THEN** 零 `protocolForeignDep` / 零 `protocolUndeclaredDep` / 零 `protocolUnlinked`（射程外）；`orphaned` 列报该文件但不判

#### Scenario: 软性继承三链接

- **WHEN** 构造三元素各缺一条链接：① 未接线（Rust 入口无 `#[path] mod api_gen;`）；② 缺 `impl Ops for ()` 见证；③ TS 缺 `satisfies typeof apiGen.X`
- **THEN** 各判一条 `protocolUnlinked`（warn），`message` 分别点名 S1 / S2 / S3 与期望文件；同一元素同时缺两条仍只一条（`message` 点明多条）

#### Scenario: 配置豁免与 arity 随动

- **WHEN** 在 `<archi_dir>/config.json` 写 `checks = ["protocolForeignDep"]` 成对条目与 `checks = ["protocolUnlinked"]` 单元素条目
- **THEN** 两者合法（封闭集含三新值）；写 `checks = ["apiConstructorDeclared"]` / `["apiRefMissing"]` ⇒ 显式 `Err`（未知值并列 22 个合法值）；arity 校验（单元素 11 值 / 成对 11 值，以实测为准）随动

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

### 模块增量：schema.json 退役与原生协议（retire-schema-json-for-native-protocol）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/core/archi/src/api/check.rs` | 判据单点（12 值） | `ArchiApiFindingKind` 12 值 + `ALL`；`category_of` 八组（`protocol` 新组、`schema` → `api`、`constructor` 删）；`severity(kind, element_has_code)` 单点（两闸 `error`、`protocolUnlinked` `warn`）；求值顺序（并列段 ⓐ `apiMissing` / ⓑ `docMissing` / ⓒ `apiEntryMissing`；实现段 ①②③；pair 锚点 + 两闸）；`remedies` 出路句换原生协议口径 |
| `crates/core/archi/src/drift/report.rs` | 词表与处置层 | `ArchiApiFindingKind::ALL: [Self; 12]` 长度断言；`api_fix_scope` 12 行（`protocolForeignDep` → `Api`、`protocolUndeclaredDep` → `RelationApis`、`protocolUnlinked` → `Api`）；`FixScope::Schema` → `Api`（线词 `api`）；`severity` 的 P1 / P3 成员随动 |
| `crates/core/archi/src/drift/config.rs` | 看护配置 | `checks` 封闭集 21 → 22 值；arity 表随动；`apiConstructorDeclared` / `apiRefMissing` 离场、三协议值进场 |
| `crates/core/archi/src/api/format.rs` | 收录集单点 | `protocol_addresses(root)` 为两闸与 `archi_api_format` 唯一射程来源；`protocolUnlinked` 的接线事实（入口 `#[path] mod api_gen;`）由同一取数面提供 |
| `crates/core/archi/src/api/extract/**` + `scan/**` | 依赖事实与协议声明集 | `scan` 读 `.i.*` 产出 `use` / `import` 事实（`protocolUndedeclaredDep` 与 `protocolForeignDep` 的输入）；协议声明集提供见证 / 链接（`protocolUnlinked` 的输入） |
| `crates/core/archi/src/api/check_test.rs` + `tests/corpus/drift/**` | 语料与基线 | 十二值逐值正反例、两闸与软性继承用例、改名 / 退役断言；`DRIFT_CASES` 金样按实现期实测重录（旧 `.schema.json` 夹具换协议 i 文件两态）；基线表写进 `reports/` |
| `desktop-archi-drift` / `desktop-archi-gate` | 消费面（同批随动） | `severity` / `FixScope` / `checks` 词表 / `error` 档成员 / 反馈取段随本能力词表；`passed` 三合取与 `status == errors ⟺ passed == false` 不变量逐字不变 |
