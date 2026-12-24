## MODIFIED Requirements

### Requirement: 无 `path` 的声明接口面诊断（`apiWithoutPath`）

`archi::drift` 的模型诊断段 SHALL 产出 `apiWithoutPath`，与 `noPath` 并列落于 `model.warnings[]`：

- **判据恰两条（本变更换锚）**：**元素有协议地址**（`api` 显式路径 **或** `api` 省略且 `entry` 可派生出默认协议地址）**且** `element.path.is_empty()`。MUST NOT 引入第三条判据（不判 `kind`、不判 i 文件是否在盘作门槛——`message` 里点名协议地址的盘面事实即可）；`api = "none"` 与派生不出的元素（无 `entry` / `entry = "none"`）MUST NOT 触发本值。
- **对所有 `kind` 一致产出**：`package` / `module` 的该组合此前只有 `noPath`，`composite` 的该组合此前零告警——新条目 MUST NOT 被 `noPath` 的 kind 分档继承。
- **落点与档位**：条目 SHALL 落在 `model.warnings[]`（`drift/mod.rs` 的 `model_warnings` 构造段），档位恒 `warn`——MUST NOT 进 `errors[]`、MUST NOT 进 `apiFindings[]`、MUST NOT 影响 `passed` 与 `status`（`passed` 的三合取形状逐字不变）。
- **`occurrences` 粒度按元素**：恰一条——`file` 为该元素的**协议地址**（`api::paths::api_rel`，显式 `api` 或派生）；`line = 0`。`noPath` 的 `occurrences` 为空数组，两者都停在元素级、MUST NOT 铺开到逐行。
- **`message` 三要素**：① 点名元素 FQN 与 `kind`；② 说明「协议面不在任何判据射程」（对账 / 收录集都以 `path` 非空为前提）；③ 说明「协议文件在盘也从未被读取」（带该元素的协议地址）。**措辞按协议口径**（旧「接口面 / `schema` / `.schema.json`」零命中）。
- **报告 `version` 零递增**：`model.warnings` 是既有字段，新增的是**条目类别**而非字段面；消费方对未知 `kind` 沿用开放词表纪律。
- **工具面出口**：该条目随 `archi_check` 的 `modelWarnings[]` 原样出线（含 `kind` / `from` / `message` / `occurrences`）——工具面 MUST NOT 为它单开字段或计数位。

#### Scenario: composite 的无声组合被点名

- **WHEN** 构造一个 `kind = composite`、`api` 省略且 `entry` 可派生、`path` 为空、协议地址上 `.i.rs` 在盘的元素并跑一次检查
- **THEN** `model.warnings` 含一条 `kind = "apiWithoutPath"` 条目：`from` 为该 FQN、`message` 点名「协议面不在判据射程」与「协议文件在盘但从未被读取」、`occurrences` 为该元素一条（协议地址 + `line = 0`）；`noPath` **不**产出（`composite` 豁免）；`passed` 与 `status` 不受影响

#### Scenario: 与 noPath 并列而不互相顶替

- **WHEN** 构造一个 `kind = module`、`api` 显式路径、`path` 为空、协议文件在盘的元素并跑一次检查
- **THEN** `model.warnings` 同时含 `noPath` 与 `apiWithoutPath` 两条，各带自己的 `message`；`apiWithoutPath` 的 `occurrences` 恰一条（协议地址 + `line = 0`）、`noPath` 的为空数组

#### Scenario: 无协议地址的元素零 apiWithoutPath

- **WHEN** 构造 `api = "none"` 或 `entry = "none"` 且 `api` 省略、`path` 为空的元素
- **THEN** `model.warnings` 无 `apiWithoutPath` 条目（无协议面可承诺）；`noPath` 按 kind 分档照常

#### Scenario: 不进 passed 与判据面

- **WHEN** 一份报告除该条目外零 `errors`、零结构错、零 error 档 `apiFindings`
- **THEN** `passed = true`、`status = warnings`；条目不出现在 `errors[]` 与 `apiFindings[]`；`ArchiApiFindingKind` 十二值集逐字不变；`ArchiDriftKind` 仍十值（`apiWithoutPath` 插在 `globImport` 之前、`globImport` 恒末位）、`drift_fix_scope` 仍十行（`apiWithoutPath` → `FixScope::Path`）、`FixScope` 九值（改名见「报告结构与 status 五值」）

### Requirement: 架构域看护配置（豁免与扫描排除）

架构域配置 SHALL 落 `<archi_dir>/config.json`（路径经 `foundation::layout` 派生），字段面封闭为**两项**（`ignore` / `exclude`，形态与严格性逐字沿用）：

- **归属面写死**：工作区 `.dev-team/config.json` 管**执行**，本文件管**看护策略**；MUST NOT 出现第三个配置文件。
- **缺失即空配置**：文件不存在 SHALL 视为 `{ ignore: [], exclude: [] }`。
- **`pathRules` 第三键已删除**（`deny_unknown_fields` 保留）。
- **`ignore` 条目形态（两级锚点互斥）**：单元素条目（`element`）或元素对条目（`from` + `to`）之一。
- **严格性**：未知键拒绝；`reason` 必填非空白；`element` / `from` / `to` SHALL 为模型内存在的元素 FQN；`ignore[].checks` SHALL 必填、非空，取值 SHALL 为**封闭 22 值**（漂移 `ArchiDriftKind` **十值** + 契约 `ArchiApiFindingKind` **十二值**）之一——**旧 `apiConstructorDeclared` / `apiRefMissing` 不再是合法值**（`Err` 并列全合法值）、**新增 `protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked` / 新 `apiMissing` / `apiUnfulfilled` 为合法值**；`checks` 与锚点形态 arity 不匹配 SHALL `Err` 并列「本形态可用检查项」（单元素 **12** 值 / 成对 **10** 值，以实测清单为准）；`exclude[]` SHALL 为文件级 glob。
- **语法错与语义错可辨**：配置文件 JSON 语法错 SHALL 归 `ConfigError::Syntax` → `CheckError::Syntax`；未知键 / `reason` 缺失 / 非法条目 / 顶层非对象 / 读取失败 SHALL 归 `ConfigError::Invalid` → `CheckError::Config`。
- **粒度封闭 / 零读取面扩张**：逐字沿用。

#### Scenario: 配置文件缺失零豁免

- **WHEN** `<archi_dir>/config.json` 不存在而代码存在未声明依赖
- **THEN** 检查照常执行并按档位报出（零豁免生效），零报错、零 warning 关于配置文件缺失

#### Scenario: checks 必填与非空

- **WHEN** 配置某条 `ignore` 缺 `checks`（如旧 pair 条目 `{ from, to, reason }`），或 `checks = []`
- **THEN** 两次均显式 `Err`（文案分别指明缺 `checks` / `checks` 不得为空），检查不执行、不落报告

#### Scenario: 词表换代与未知检查项

- **WHEN** 配置 `checks = ["apiConstructorDeclared"]`、`checks = ["apiRefMissing"]`、`checks = ["siblingOverlapp"]` 各一次；另配 `checks = ["protocolForeignDep"]` 的成对条目与 `checks = ["protocolUnlinked"]` 的单元素条目
- **THEN** 前三者均显式 `Err`（未知值并列 22 个合法值，两退役值零命中）；后两者合法（进入对应 arity 面）；arity 不匹配照旧 `Err` 并列本形态可用清单

#### Scenario: 锚点形态互斥与补全

- **WHEN** 配置混写锚点、缺 `to`、缺 `from` 三例
- **THEN** 三次均显式 `Err`（文案指明形态混写 / 缺 `to` / 缺 `from`），检查不执行、不落报告

#### Scenario: reason 必填与元素存在性

- **WHEN** 配置写 `{ element: "App.Billing", checks: ["noPath"] }`（缺 reason），或 `element = "App.Ghost"`（模型内不存在）
- **THEN** 两次均显式 `Err`（文案分别指明缺 reason / 未知元素），检查不执行、不落报告

#### Scenario: 未知键被拒与工作区配置零影响

- **WHEN** 配置文件写 `{ ignores: [ … ] }` 或旧第三键 `pathRules`；对照审查工作区 `config.json` 的 `KNOWN_KEYS` / schema 镜像 / 前端 config 页
- **THEN** 前者显式 `Err`（未知字段）；后者三者零变化

### Requirement: 报告结构与 status 五值

检查 SHALL 产出单一报告结构（全仓模式唯一），字段面 SHALL 覆盖：

```jsonc
{
  "version": 5,
  "timestamp": "2026-12-01T08:31:12Z",
  "root": "/abs/path",
  "change": "archi-model-path-entry",
  "modelHash": "sha256:…",

  "model": {
    "elements": 64, "relations": 182,
    "structuralErrors": [ … ],        // 读存量模型遇错也照录（含 outsidePath / duplicatePath）
    "warnings": [ … ]                 // pathNotFound / noPath / apiWithoutPath
  },
  "scan": { "scannedFiles": 432, "excluded": [ … ], "unmatchedFiles": [ … ],
            "matched": [ … ], "unresolved": [ … ] },
  "errors":   [ { "kind": "unfulfilledDeclaration", … } ],
  "warnings": [ { "kind": "undeclaredDependency", … } ],
  "suppressed": [ { "kind": …, "element": null, "from": …, "to": …, "reason": … } ],
  "apiFindings": [ { "kind": "apiMissing", "category": "api", "element": …,
                     "target": null, "message": …, "occurrences": [ … ] } ],
  "status": "warnings"
}
```

- **`status` 五值封闭 / 推导序不变 / `passed` 三合取**：逐字沿用（`errors` 档成员随判据词表换面，见 `desktop-archi-api-check`）。
- **`occurrences` 聚合**：逐字沿用。
- **`suppressed` 必留痕**：五键与两种锚点形态逐字沿用。
- **`modelHash`**：`graph/model/*.toml` 聚合哈希，逐字沿用（协议文件与文档不在模型收面内）。
- **词汇封闭且单点**：报告自带**三组**封闭词汇——`status`（五值）、漂移条目 `kind`（**十值**，含 `apiWithoutPath` / `globImport`）、契约判据 `kind`（`ArchiApiFindingKind` **十二值**：`apiUnfulfilled` / `apiMissing`（新占位）等，见 `desktop-archi-api-check`）。`checks` 的 **22 值**词表 = 上述两组之并（由两组 `ALL` 拼出）。`DiagnosticKind`（结构诊断 **11 类**，含 `outsidePath`）与 `EdgeMark` / `NodeMark` 语义面各不相同。
- **`version`**：`5`（`suppressed` 条目重做后）；本变更**不改报告字段面**（词表换代不改结构），`version` 不递增；`ArchiSuppressVia` 零命中。
- **处置层是进程内派生态，不进报告**：`FixScope`（**九值**，本变更把 `Schema` 改名 **`Api`**——线词 `schema` → `api`，值序与层归属不变：`elementExists` / `kind` / `hierarchy` / `relation` / `relationApis` / `path` / `entry` / **`api`** / `doc`）；`FixTarget`（二值）手写；`drift_fix_scope(ArchiDriftKind)` 十行（`apiWithoutPath` → `Path`、`globImport` → `Relation`）；**`api_fix_scope(ArchiApiFindingKind)` 十二行**——`apiUnfulfilled` / `apiUndeclared` / `apiUnexpected` / `apiShadowing` / 新 `apiMissing` / `protocolUnlinked` / `protocolForeignDep` 归 `Api`；`apiRelationMismatch` 与 `protocolUndeclaredDep` 归 `RelationApis`；`docMissing` 归 `Doc`；`apiEntryMissing` / `apiNestedCrossCrate` 归 `Entry` / `Kind`（按既有分类）；**`Api` 这一名即旧 `Schema` 位**。两薄壳 SHALL 是契约 `properties` 声明的 op（关系名单的名字面）。**本枚举 MUST NOT 表达相位**。
- **`scan` 三面按条目级账目验收**：逐字沿用（本变更后 `scan` 多读 `.i.*` 的依赖事实与归属，条目级账目随之重录）。

#### Scenario: 五值可辨

- **WHEN** 分别以「零模型」「有模型但零可判文件」「零读数组件」「仅 warn 档违例」「存在 P1 / P3 的 error 档违例」构造五次检查
- **THEN** `status` 依次为 `skipped` / `noChanges` / `clean` / `warnings` / `errors`；`skipped` 与 `noChanges` 的报告 `errors` 均为空且不带任何「通过」语义字段

#### Scenario: 词表换代与 checks 长度

- **WHEN** 审查报告的 `kind` 词汇面与 `checks` 词表
- **THEN** 漂移组十值、契约组**十二值**、`checks` 由两组 `ALL` 拼出为 **22 值**；`apiConstructorDeclared` / `apiRefMissing` / `schemaMissing` 三词在报告与语料内零命中；`apiUnfulfilled` / 新 `apiMissing` / 三协议判据逐名在场

#### Scenario: FixScope 改名与映射随动

- **WHEN** 审查 `FixScope` 的 `ALL` / `as_str` / `layer` 与 `api_fix_scope` 的十二行
- **THEN** `FixScope` 九值含 `Api`、`Schema` 零命中（`as_str` 线词 `api`）；`layer()` 的拓扑 / 登记分组不变（`Api` 属登记层）；`api_fix_scope` 与 `ArchiApiFindingKind::ALL` 十二值逐值相等（新增 kind 未补映射即编译期红）；`protocolUnlinked` / `protocolForeignDep` → `Api`、`protocolUndeclaredDep` → `RelationApis`；`FixScope` / `FixTarget` 在两份绑定产物与报告 JSON 里零键

#### Scenario: outsidePath 无痕换代

- **WHEN** 审阅一份含结构诊断的报告 JSON 与 `DiagnosticKind::ALL`
- **THEN** 结构诊断条目 `kind = "outsidePath"`（含 `path` / `entry` / `api` 三字段越界，message 点名字段）；`entryOutsidePath` 在 crate / bindings / 前端三处零命中；`DiagnosticKind::ALL` 长度仍 11

#### Scenario: suppressed 五键与 version 5

- **WHEN** 审阅一份含配置抑制条目的报告 JSON 与 `REPORT_VERSION`
- **THEN** `version = 5`；`suppressed[]` 条目键集恰为 `kind` / `element` / `from` / `to` / `reason`；零 `via` / `file` / `line` 键；`ArchiSuppressVia` 零命中

#### Scenario: apiFindings 并列而不混装

- **WHEN** 报告同时含 1 条 `warnings` 与 38 条 `apiFindings`（全部 `docMissing`）
- **THEN** `warnings` 仍只 1 条、`status = warnings`、`passed` 不受这 38 条影响；两类条目不互相出现

#### Scenario: 报告 version 不随词表换代

- **WHEN** 对照改动前后的报告 JSON 键集
- **THEN** 键集逐字相同（`apiFindings` 的 `kind` / `category` 取值面随 12 值词表换代）；`version` 仍为 5；`modelHash` 随模型字节变化

### Requirement: 判定单源与消费面同源

架构漂移的判定 SHALL 只有一处实现（`crates/core/archi` 的漂移判定纯函数）。消费面 SHALL 为五处调用点——IPC 命令面（`archi_drift(root, mode)`）、implement 相位门禁 runner、initialize 基线门禁 runner、引擎工具面（`archi_check` 的恒全量调用）、引擎收口自检（archi 会话自然收敛前的恒全量调用）——MUST NOT 各写一份归属 / 定级 / 状态推导；报告结构体 SHALL 为全部消费面共用的唯一形状。

- **引擎两面的入参恒定**、**引擎面零写盘**、**取消除外**逐字沿用。
- **错误面四值封闭**：`CheckError` 为 `Stopped` / `Config` / `Scan` / `Syntax`。**`Syntax` 承接输入架构资产语法错——本变更后为协议文件语法错**（`*.i.rs` / `*.i.ts` 的 parser 失败；文案含文件相对路径与解析器行列）与看护配置 JSON 语法错 / `Cargo.toml` 非法 TOML；**旧 `.schema.json` 不再是输入**。`Config` 仍承接语义非法（看护配置条目 / 协议命名 `ApiError::Contract`）；`Scan` 仍承接扫描硬失败。
- **并发扫描（已知限制，零代码护栏）**：逐字沿用。

#### Scenario: 命令面与门禁面逐字段同源

- **WHEN** 以同一 root、同一模式（增量）与同一变更集分别经 `archi_drift` 命令与门禁 runner 触发检查
- **THEN** 两份报告除 `timestamp` / `change` 与落盘路径外逐字段相等

#### Scenario: 全量面同源

- **WHEN** 以同一 root 分别经 `archi_drift(root, "full")` 与 initialize 基线门禁、引擎工具面、引擎收口自检触发全量检查
- **THEN** 四份报告除 `timestamp` / `change` / 落盘与否外逐字段相等；`passed` 派生面四处一致

#### Scenario: 语法错承接对象换协议

- **WHEN** 把某协议文件改成语法不合法（绕过写闸）后跑一次全量检查
- **THEN** 判定返回 `CheckError::Syntax`（文案含协议文件相对路径与解析器行列）；盘上已不在 `.schema.json` ——把一份 `.schema.json` 改成坏 JSON **不再**产生 `CheckError::Syntax`（停读）

#### Scenario: 零第二套判定

- **WHEN** 审查命令面、infra runner、`sdk/archi_tool.rs` 的判定分支与 `sdk/preclose.rs` 的源码
- **THEN** 五处调用点均只做「取输入 → 调判定纯函数 → 项目 / 落盘」，无归属匹配、无定级分支、无 status 推导的第二份实现

## Module Contract

| 模块 | 职责 | 关键契约 |
|---|---|---|
| `crates/core/archi/src/drift/mod.rs` | 判定装配 | `apiWithoutPath` 换锚（api 有地址 ∧ `path` 空；message 换协议口径）；`CheckError::Syntax` 承接协议语法错；`model_warnings` 的 occurrence 取 `paths::api_rel` |
| `crates/core/archi/src/drift/report.rs` | 词汇与处置层 | `ArchiDriftKind::ALL` 十值不变；`ArchiApiFindingKind::ALL` 12 值（`as_str` 同序）；`FixScope` 九值（`Schema` → `Api`，线词 `api`）；`api_fix_scope` 12 行；`severity` 的 P1 / P3 / P4 成员随动；`DiagnosticKind::OutsidePath` 只经 `as_str` 借用 |
| `crates/core/archi/src/drift/config.rs` | 看护配置 | `checks` 封闭集 21 → 22 值（删 2 增 3 + 两条改名）；arity 表（单元素 12 / 成对 10，按实测清单）；`ignore` / `exclude` 严格性逐字不变 |
| `crates/core/archi/src/api/check.rs` | 判据单点 | `category_of` 八组（删 `constructor`、增 `protocol`、`schema` → `api`）；两协议闸落 pair 面；`protocolUnlinked` 落元素锚点层（见 `desktop-archi-api-check`） |
| `crates/core/archi/src/scan/**` | 扫描面 | 读 `.i.*` 的依赖事实与协议地址归属（`scan` 三面条目级账目重录）；`is_generated_file_name` 仍为命名判据单点 |
| `crates/core/archi/src/drift/mod_test.rs` / `report_test.rs` / `config_test.rs` | 语料 | 十值漂移 / 十二值判据 / `FixScope` 改名与 12 行映射 / `checks` 22 值 / `apiWithoutPath` 换锚 / `outsidePath` 三字段 / `duplicatePath` 三对象；`DRIFT_CASES` 金样按实测重录 |
| `crates/infra/archi/src/runner.rs` | 门禁 runner | `CheckError::Syntax` 的范围换协议语法；报告落盘 / `passed` 派生逐字不变 |
