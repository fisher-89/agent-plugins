## MODIFIED Requirements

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

#### Scenario: 两新闸恒 error 而软性继承恒 warn

- **WHEN** 构造三条判据各一条：`protocolForeignDep`、`protocolUndeclaredDep`、`protocolUnlinked`
- **THEN** 前两条恒 `error`（元素有代码 / 无代码皆同）；第三条恒 `warn`（不进 `passed`）；`status` 由 `error` 档决定

#### Scenario: 不可判降级

- **WHEN** 某元素协议声明 `foo`、代码未导出 `foo`，而该元素的引用方文件命中 `scan.unresolved[]`（宏生成 `mod`）
- **THEN** 该条落 `warn`（`message` 点名 `unresolved` 的 file 与 message），`passed` 不因它变假；去掉该 `unresolved` 后同一条转 `error`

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

### Requirement: 契约判据词汇封闭十一值与开放分类

契约判据 SHALL 归入**平行封闭枚举** `ArchiApiFindingKind`（**本变更扩为十二值**，线格式 camelCase），MUST NOT 并入既有 `ArchiDriftKind`：

| 枚举值 | 线格式词 | 语义 | 类别 |
|---|---|---|---|
| `ApiEntryMissing` | `apiEntryMissing` | **该元素没有可用入口**：`entry` 未声明（`Absent(Undeclared)`）**或**判为不可用（`Invalid(_)`）——越界与同入口已在装载期 `outsidePath` / `duplicatePath`，检查期不可达 | `entry` |
| `ApiUnexpected` | `apiUnexpected` | 留白被违反（**单形态**）：`api = "none"` 而派生协议地址上 **i 文件在盘** | `entry` |
| **`ApiUnfulfilled`** | **`apiUnfulfilled`** | **有约定无兑现**（旧 `apiMissing` 改名）：协议声明集声明的 op / 类型在实现导出集里不存在 | `contract` |
| `ApiUndeclared` | `apiUndeclared` | 实现有 external 面但协议未声明（**唯一完备性判据**，只报非 Function；`warn`） | `contract` |
| `ApiRelationMismatch` | `apiRelationMismatch` | 关系 `apis` / `types` 的名字不在目标元素**协议公共面**（`pub trait Ops` 方法 / `pub` 类型 / 协议 reexport）——未导出 / 内部定义 / 协议里完全缺席都算；目标无协议地址（`api = none` / `path` 空 / 派生不出）跳过不报 | `relation` |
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

#### Scenario: 两条退役判据不再有生产者

- **WHEN** 构造旧场景：schema 已退役后的模型里 `properties.new` 与跨元素 `$ref` 均已不存在；给某元素写协议 `use crate::other::api_gen::Foo;` 且 relation 未列
- **THEN** `apiConstructorDeclared` / `apiRefMissing` 零条目；该 `use` 判 `protocolUndeclaredDep`（不判 `apiRefMissing`）；类型目标不在盘 / 不存在由编译器报错（已接线 2 份），判据面不补第二份

#### Scenario: category 八组无空组

- **WHEN** 遍历十二判据值并取 `category_of`
- **THEN** 八组各自至少一个成员（`entry` / `contract` / `relation` / `reexport` / `nesting` / `protocol` 三成员 / `doc` / `api`）；无 `constructor`、无 `schema` 组、无空串、无空组；无第九值

#### Scenario: schemaMissing 词位腾让与新 apiMissing

- **WHEN** 三个 `path` 非空元素：一为 `api` 省略且 `entry` 可用而协议文件在盘（声明集为空）、一为同条件但协议文件不在盘、一为 `api = "none"`
- **THEN** 前者零判据（合法空协议）；中者恰一条 `apiMissing`（`category = api`，`warn`）；后者零 `apiMissing`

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
- **② 的声明集 / 导出集口径**：声明集 = **协议声明集**（`pub trait Ops` 方法 / `pub` 类型 / `pub use` reexport；TS `export declare` / `interface` / `type` / `export type {…} from`）；导出集 = **实现导出集**（元素边界内的 `external` 代码导出，**排除协议文件**；TS 经入口导出闭包可达，见 `desktop-archi-api`）。记号逐字沿用：名字比较按字面（MUST NOT 跨语言大小写转换或驼峰归一）；TestOnly 符号不计入实现存在性；签名 / 成员完整性归编译器（已接线 2 份）与 `apiUnfulfilled` 存在性判据。
- **`apiUndeclared` 只读协议声明集**，MUST NOT 并读 markdown；协议声明的伴生 / 内部符号不算未声明导出（`type_only` 来源排除逐字沿用）；`apiUndeclared` 仍只报**非 Function** 符号。
- **`apiRelationMismatch` 的取值域**：目标元素协议公共面（`pub trait Ops` 方法 / `pub` 类型 / 协议 reexport），目标无协议地址则跳过不报，留白面照报；公共导出名可进 `apis` 或 `types` 任一清单（消费侧种类判据不变）。
- **pair 锚点的形状不变**；pair 锚点 MUST NOT 引用 `Model.relations`（`protocolForeignDep` / `protocolUndeclaredDep` 例外——它们本就以 `use` 事实 + relation 名单为输入：`protocolUndeclaredDep` 读 `apis ∪ types`，`protocolForeignDep` 只看目标是否协议文件）。
- **零第二份判定**：十二判据 SHALL 只有一处实现（`crates/core/archi/src/api/check.rs`），命令面与门禁面 MUST NOT 各写一份。
- **零启用前置**：判据面 MUST NOT 有「接口面是否启用」这一层——全部 `path` 非空元素恒参与判据。

#### Scenario: 协议声明 op 而代码无

- **WHEN** 元素协议在案、入口存在，`pub trait Ops` 声明 `parse` 与 `all_conclusions` 两个 op，实现只有 `parse`
- **THEN** 报一条 `apiUnfulfilled`，点名 `all_conclusions`；同元素不再出第二条实现段判据（首错）

#### Scenario: class 成员 / 签名归编译器

- **WHEN** 协议声明 class `Widget`（构造 / 静态 / 方法）与 function `parse`，实现分别写 `impl WidgetProtocol for Widget` 与 `pub fn parse`，签名故意与协议不一致
- **THEN** 判据面零 `apiUnfulfilled`（存在性成立）且零签名判据；签名不符由编译器报 E0046 / E0053 / E0308；脚本 MUST NOT 归一化比较签名

#### Scenario: 协议未在盘即实现段短路

- **WHEN** 某元素 `api` 省略且 `entry` 可用、派生 md 在盘而协议 i 文件不在盘（入口存在、代码有导出）
- **THEN** 该元素恰一条 `apiMissing`（新），零 `apiUnfulfilled`（无声明集）

#### Scenario: 并列段并列

- **WHEN** 某元素派生 md 与协议 i 文件都不在盘、入口未声明
- **THEN** 恰三条（`docMissing` + `apiMissing` + `apiEntryMissing`）；把 `entry` 写成 `"none"` 后回到两条（`api` 省略且无 entry ⇒ 派生不出 ⇒ `apiMissing` 也消失）

#### Scenario: api = none 的求值链与 i 文件在盘

- **WHEN** 两个 `api = "none"` 元素：一为派生目录里有协议 i 文件且 md 不在盘；一为派生目录干净且 md 也不在盘；两者都声明 `entry = "none"`
- **THEN** 前者两条：`apiUnexpected`（`error`）+ `docMissing`（`warn`）；后者一条 `docMissing`；两者均零 `apiEntryMissing` / 零 `apiMissing`

#### Scenario: 越界与重复在检查期不可达

- **WHEN** 构造 `entry` 或 `api` 落在 `path` 之外、或两元素声明同一 `entry` / 同一 `api` 的模型，调检查面
- **THEN** 模型在装载期即停摆（`outsidePath` / `duplicatePath`），检查面不产出任何 `apiFindings`；判据面 MUST NOT 存在第二份越界 / 重复探测分支

#### Scenario: protocol 两闸与元素锚点互不遮蔽

- **WHEN** 某元素同时缺 `impl Ops for ()` 见证（S2）且其协议 `use` 了一个未在 relation 声明的名字
- **THEN** 恰两条：`protocolUnlinked`（元素锚点，warn）与 `protocolUndeclaredDep`（pair 锚点，error）；两条互不挤占、互不遮蔽

#### Scenario: 声明集含协议 reexport 且正反可判

- **WHEN** 在同一个真实抽取夹具上分别跑两份协议：一份 `pub use ask::api_gen::validate;`（协议 reexport，relation 声明 `validate`）、一份协议只声明 `validate` 而实现只有别名 `ask_validate`
- **THEN** 前者零 `apiUnfulfilled`（reexport 进声明集且导出集有同名 `Function`）；后者恰一条 `apiUnfulfilled` 点名 `validate`

### Requirement: error 档的修复路径唯一化

`apiUnfulfilled`（旧 `apiMissing` 改名）是「声明有、实现无」的 `error` 档判据（能阻断归档：`passed = errors 空 ∧ model.structuralErrors 空 ∧ error 档 apiFindings 空`）；`apiRelationMismatch` 与两条协议红线闸是 P1 `error` 档判据（修复在模型关系 / 协议文件写法）。本条 SHALL 把「实现缺口怎么才能消失」写成唯一路径，使 `error` 档名副其实：

- **唯一合法修复 = 改代码追上协议**：`apiUnfulfilled` 的对象是「协议已声明而代码未兑现」。修复动作 SHALL 恰为「改实现（导出 / 实现体 / 见证）使代码满足协议文件」。该路径 MUST NOT 需要改协议、MUST NOT 需要改本能力的任何判据。`apiRelationMismatch` 的修复路径不同（改模型关系里的名字或先在目标协议导出）；`protocolForeignDep` 的修复是改协议 `use`（指向别的元素的协议文件或 std / 外部类型库）；`protocolUndeclaredDep` 的修复是把名字补进 relation 的 `apis ∪ types`（或删掉该 `use`）。四者 MUST NOT 互相冒充。
- **出路文案按入口语言分派（判据结论不分叉）**：`apiUnfulfilled` 的出路句 SHALL 按 `paths::entry_language` 分派——Rust 入口给 `pub fn` / `impl Ops for ()` 见证 / 接线；TypeScript 入口给 `export function` / `export const` / `satisfies typeof apiGen.x`；入口语言未知给中性措辞。
- **改协议不再是修复路径**：实现相位对协议文件的修改不受 `<archi_dir>/models/**` 相位锁机械保护（协议随入口在源目录，见风险）——纪律由 prompt / 写闸命名面承担；若实现方判定协议写错或不可实现，正确动作是 `backtrack` 回 dev-design 修订协议（或请用户改用架构页会话）。
- **判据面词汇**：`ArchiApiFindingKind` 十二值、`error` 档 = `apiUnfulfilled`（有代码）+ P1 六项（含两协议闸与 `apiRelationMismatch`）、`docMissing` / 新 `apiMissing` / `protocolUnlinked` 恒 `warn` 只抬 `warnings` 且不影响 `passed`、`status == errors ⟺ passed == false` 的不变量、报告并列槽位 `apiFindings`——逐字不改。签名判据（`apiSignatureMismatch`）仍不在词汇。
- **不得以「实现相位不能改契约」为由放松判据**：MUST NOT 把判据降档、MUST NOT 把 `error` 档移出 `passed`、MUST NOT 为「协议手写在前、实现跟上在后」加白名单——`error` 档在 implement 期变红是**设计意图**（协议先行、实现跟上）。

#### Scenario: 实现未兑现时红且修复路径唯一

- **WHEN** 某元素协议在盘并声明了 `foo`，实现未导出 `foo`，在 `implement/executor` 相位取报告
- **THEN** 报告含一条 `apiUnfulfilled`（`error` 档 ⇒ `status = errors` 且 `passed = false`）；使判据转绿的唯一动作是代码导出 `foo`（或补齐 `impl Ops for ()` 见证转发）

#### Scenario: 契约确有错时走 backtrack 而非就地改

- **WHEN** 实现方发现协议声明的签名不可实现
- **THEN** 处置路径为「停下说明冲突 → 用户决定 `backtrack` 回 dev-design 修订协议」；修订后重跑两相位，判据按新协议求值——判据面零新增 kind、零档位变化

#### Scenario: 判据面词汇与读数现状

- **WHEN** 审查 `ArchiApiFindingKind::ALL`、`error` 档成员、`category` 八组、`passed` 三合取
- **THEN** `ALL` 恰十二值；`error` 档 = `apiUnfulfilled`（有代码）+ P1 六项（`apiShadowing` / `apiNestedCrossCrate` / `apiRelationMismatch` / `apiUnexpected` / `protocolForeignDep` / `protocolUndeclaredDep`）；`protocolUnlinked` / `docMissing` / 新 `apiMissing` 恒 `warn`；`apiSignatureMismatch` 零命中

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

#### Scenario: 旧 schema 读数的归零是预期

- **WHEN** 对照改动前后的 `apiFindings` 逐 `kind` 比对
- **THEN** 旧 `schemaMissing` 桶归零（schema 不再被读）、旧 `apiMissing` 桶按改名归到 `apiUnfulfilled`、`apiRefMissing` / `apiConstructorDeclared` 桶归零；新增 `protocolUnlinked`（23 元素）与两条协议闸（实测为准）；每条变化在 change 报告内说明成因

#### Scenario: 假阳与假阴都可辨

- **WHEN** 人为让某「协议文件缺失」的元素漏报 `apiMissing`（假阴），或让某协议文件已在盘的元素也被判 `apiMissing`（假阳）
- **THEN** 前者使该桶少一、后者使该桶多一；两种偏离都判为检查器缺陷，MUST NOT 更新基线表放行

#### Scenario: sidecar 计数不变与新 case 守卫

- **WHEN** 运行既有「零第二套判据语料目录」用例与 `DRIFT_CASES` 驱动面
- **THEN** `crates/core/archi/src/api/**` 的 sidecar 计数与改动前相同；新增 case 未登记 / case 目录缺失 / 旧金样缺键三种情形各报红

### Requirement: apiMissing 出路句的 reexport 别名分支

**(本变更为 `apiUnfulfilled` 的出路句：op 别名分支退役，改指协议 reexport 与见证；判据名按词表换面为 `apiUnfulfilled`。)**

`check.rs` `remedies` 的 `apiUnfulfilled` 出路句 SHALL 保留 Rust 侧 `pub fn` / 见证 / 接线指路，MUST NOT 再引用 schema 词汇（`impl <C>Protocol` / `$defs` / `x-function`）：

- **分派不变**：出路句仍按 `paths::entry_language` 分派；Rust 分支给 `pub fn <op>`（或实现文件 `impl Ops for ()` 的见证转发）/ `#[path] mod api_gen` 接线；TypeScript 分支给 `export function` / `export const` / `satisfies typeof apiGen.x`；入口语言未知给中性措辞。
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

#### Scenario: 协议里的 `pub type` 不自证

- **WHEN** 元素协议写 `pub type RunId = String;` 与 `pub trait Ops { fn new_run_id() -> String; }`，实现只导出 `new_run_id`
- **THEN** 实现导出集不含 `RunId`（协议排除）；`apiUndeclared` 零条目；协议声明集含 `RunId` 作为 type

#### Scenario: 实现侧手写别名仍按旧口径报

- **WHEN** 对含手写 `pub type BoxToolFuture = …;` 的实现文件跑 `archi_drift` / `archi_check`，该名不在协议声明里
- **THEN** 该元素新增一条 `apiUndeclared`（`warn`、`category = contract`），名字按既有去重口径列一次；`warn` 档不抬 `passed`；`config.json` 零新增 `ignore`、协议零新增声明（本批不补数据）

## REMOVED Requirements

### Requirement: 透传条目退出 `apiMissing` 的类型面（判据读同一透传谓词）

**Reason**: 「透传条目」（`$defs` 里带外部 `$ref` 且其余键 ⊆ 注记集）是 schema 的复用词汇，已随「模块嵌套与选择性透传」一起 REMOVED；`apiMissing`（现 `apiUnfulfilled`）的类型面不再有「本地定义 vs 透传条目」二分。

**Migration**: 跨元素复用改由协议 `use` 别的元素协议文件表达（红线 R1a/R1b + 编译器守）；协议声明集里的 type 全部是本地声明，不存在「透传不算定义」的豁免。`apiUnfulfilled` 的类型面按协议声明集与实现导出集直接对账。

## ADDED Requirements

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
|---|---|---|
| `crates/core/archi/src/api/check.rs` | 判据单点（12 值） | `ArchiApiFindingKind` 12 值 + `ALL`；`category_of` 八组（`protocol` 新组、`schema` → `api`、`constructor` 删）；`severity(kind, element_has_code)` 单点（两闸 `error`、`protocolUnlinked` `warn`）；求值顺序（并列段 ⓐ `apiMissing` / ⓑ `docMissing` / ⓒ `apiEntryMissing`；实现段 ①②③；pair 锚点 + 两闸）；`remedies` 出路句换原生协议口径 |
| `crates/core/archi/src/drift/report.rs` | 词表与处置层 | `ArchiApiFindingKind::ALL: [Self; 12]` 长度断言；`api_fix_scope` 12 行（`protocolForeignDep` → `Api`、`protocolUndeclaredDep` → `RelationApis`、`protocolUnlinked` → `Api`）；`FixScope::Schema` → `Api`（线词 `api`）；`severity` 的 P1 / P3 成员随动 |
| `crates/core/archi/src/drift/config.rs` | 看护配置 | `checks` 封闭集 21 → 22 值；arity 表随动；`apiConstructorDeclared` / `apiRefMissing` 离场、三协议值进场 |
| `crates/core/archi/src/api/format.rs` | 收录集单点 | `protocol_addresses(root)` 为两闸与 `archi_api_format` 唯一射程来源；`protocolUnlinked` 的接线事实（入口 `#[path] mod api_gen;`）由同一取数面提供 |
| `crates/core/archi/src/api/extract/**` + `scan/**` | 依赖事实与协议声明集 | `scan` 读 `.i.*` 产出 `use` / `import` 事实（`protocolUndedeclaredDep` 与 `protocolForeignDep` 的输入）；协议声明集提供见证 / 链接（`protocolUnlinked` 的输入） |
| `crates/core/archi/src/api/check_test.rs` + `tests/corpus/drift/**` | 语料与基线 | 十二值逐值正反例、两闸与软性继承用例、改名 / 退役断言；`DRIFT_CASES` 金样按实现期实测重录（旧 `.schema.json` 夹具换协议 i 文件两态）；基线表写进 `reports/` |
| `desktop-archi-drift` / `desktop-archi-gate` | 消费面（同批随动） | `severity` / `FixScope` / `checks` 词表 / `error` 档成员 / 反馈取段随本能力词表；`passed` 三合取与 `status == errors ⟺ passed == false` 不变量逐字不变 |
