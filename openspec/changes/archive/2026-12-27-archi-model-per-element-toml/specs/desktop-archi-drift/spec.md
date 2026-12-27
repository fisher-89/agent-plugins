# desktop-archi-drift（delta）

## MODIFIED Requirements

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
- **`modelHash`**：`models/**/*.toml` 聚合哈希（模型声明面与契约资产同目录伴生，按递归 `.toml` 后缀收面，repo 相对路径序）；协议文件与文档不在模型收面内。
- **词汇封闭且单点**：报告自带**三组**封闭词汇——`status`（五值）、漂移条目 `kind`（**十值**，含 `apiWithoutPath` / `globImport`）、契约判据 `kind`（`ArchiApiFindingKind` **十二值**：`apiUnfulfilled` / `apiMissing`（新占位）等，见 `desktop-archi-api-check`）。`checks` 的 **22 值**词表 = 上述两组之并（由两组 `ALL` 拼出）。`DiagnosticKind`（结构诊断 **14 类**，含 `outsidePath` / `multipleElementsInFile` / `misfiledElement` / `relationNotOwned`）与 `EdgeMark` / `NodeMark` 语义面各不相同。
- **`version`**：`5`（`suppressed` 条目重做后）；本变更**不改报告字段面**（词表换代不改结构），`version` 不递增；`ArchiSuppressVia` 零命中。
- **处置层是进程内派生态，不进报告**：`FixScope`（**九值**，本变更把 `Schema` 改名 **`Api`**——线词 `schema` → `api`，值序与层归属不变：`elementExists` / `kind` / `hierarchy` / `relation` / `relationApis` / `path` / `entry` / **`api`** / `doc`）；`FixTarget`（二值）手写；`drift_fix_scope(ArchiDriftKind)` 十行（`apiWithoutPath` → `Path`、`globImport` → `Relation`）；**`api_fix_scope(ArchiApiFindingKind)` 十二行**——`apiUnfulfilled` / `apiUndeclared` / `apiUnexpected` / `apiShadowing` / 新 `apiMissing` / `protocolUnlinked` / `protocolForeignDep` 归 `Api`；`apiRelationMismatch` 与 `protocolUndeclaredDep` 归 `RelationApis`；`docMissing` 归 `Doc`；`apiEntryMissing` / `apiNestedCrossCrate` 归 `Entry` / `Kind`（按既有分类）；**`Api` 这一名即旧 `Schema` 位**。两薄壳 SHALL 是契约 `properties` 声明的 op（关系名单的名字面）。**本枚举 MUST NOT 表达相位**。
- **`scan` 三面按条目级账目验收**：逐字沿用（本变更后 `scan` 多读 `.i.*` 的依赖事实与归属，条目级账目随之重录）。

#### Scenario: 五值可辨

- **WHEN** 分别以「零模型」「有模型但零可判文件」「零读数组件」「仅 warn 档违例」「存在 P1 / P3 的 error 档违例」构造五次检查
- **THEN** `status` 依次为 `skipped` / `noChanges` / `clean` / `warnings` / `errors`；`skipped` 与 `noChanges` 的报告 `errors` 均为空且不带任何「通过」语义字段

#### Scenario: 报告词汇与 DTO 词汇互不混用

- **WHEN** 审查报告 `kind` 词汇与 `desktop-archi-model` 的 `DiagnosticKind` / `EdgeMark` / `NodeMark`
- **THEN** 各词汇组各自单点定义、互不复用；报告结构模块为 `status`、漂移条目与契约判据各持一份 `ALL` 常量；`ambiguousOwner` 在漂移组零命中（**十值**）

#### Scenario: suppressed 五键与 version 5

- **WHEN** 审阅一份含配置抑制条目的报告 JSON 与 `REPORT_VERSION`
- **THEN** `version = 5`；`suppressed[]` 条目键集恰为 `kind` / `element` / `from` / `to` / `reason`；零 `via` / `file` / `line` 键；`ArchiSuppressVia` 零命中

#### Scenario: FixScope 改名与映射随动

- **WHEN** 审查 `FixScope` 的 `ALL` / `as_str` / `layer` 与 `api_fix_scope` 的十二行
- **THEN** `FixScope` 九值含 `Api`、`Schema` 零命中（`as_str` 线词 `api`）；`layer()` 的拓扑 / 登记分组不变（`Api` 属登记层）；`api_fix_scope` 与 `ArchiApiFindingKind::ALL` 十二值逐值相等（新增 kind 未补映射即编译期红）；`protocolUnlinked` / `protocolForeignDep` → `Api`、`protocolUndeclaredDep` → `RelationApis`；`FixScope` / `FixTarget` 在两份绑定产物与报告 JSON 里零键

#### Scenario: modelHash 随模型变化

- **WHEN** 修改任一 `models/**/*.toml` 字节后重跑（本批零模型字节改动，故以临时改动构造这一例）
- **THEN** `modelHash` 变化；未修改模型时两次运行的 `modelHash` 相同（本批的常态即此分句：模型未改，两跑逐字相同）；只改同目录 `<叶段>.md` 或 `.i.*` 时 `modelHash` 不变

#### Scenario: apiFindings 并列而不混装

- **WHEN** 报告同时含 1 条 `warnings` 与 38 条 `apiFindings`（全部 `docMissing`）
- **THEN** `warnings` 仍只 1 条、`status = warnings`、`passed` 不受这 38 条影响；两类条目不互相出现

#### Scenario: 依赖 API 面不新增报告字段

- **WHEN** 审查含 `undeclaredApi` 与 `unusedDeclaration` 的报告 JSON
- **THEN** `errors[]` / `warnings[]` 的条目键集与不含二者时逐字相同（`kind` / `from` / `to` / `message` / `occurrences`）；多出的名字只出现在 `message` 内；`version` 为 5

#### Scenario: 观察项字段离场

- **WHEN** 审阅任一 `version = 5` 报告的键集
- **THEN** 零 `observations` 键；`errors[]` 的 `kind` 取值面含 `unfulfilledDeclaration` / `unusedDeclaration`；`ArchiObservationKind` 在 crate、bindings、前端三处零命中；`ArchiDriftKind::ALL` 长度恰 **10**

#### Scenario: 词汇面扩一值带动绑定恰一值

- **WHEN** 执行 `bindings:export` 并比对 `bindings.ts` / `bindings.zod.ts` 与前端断言
- **THEN** `ArchiDriftKind` 的 union 与 `ArchiDriftKindSchema` 恰为十值：`"apiWithoutPath"` 与 `"globImport"` 追加在两条范围判据之后（前八值序逐字不变）；`ArchiDriftSuppressedEntry` 的绑定形态为 `kind` / `element?` / `from?` / `to?` / `reason` 且 `ArchiSuppressVia` 消失；`src/lib/ipc.test.ts` 的 `ARCHI_DRIFT_KINDS` 与「十值」断言同批随动；`bindings.zod.check.ts` 与命令清单零 diff、零新增 DTO 类型、`PairFacts` / `EdgeReport` 零绑定键（工具线面不进 IPC）；生成物 MUST NOT 手编

#### Scenario: 词表换代与 checks 长度

- **WHEN** 审查报告的 `kind` 词汇面与 `checks` 词表
- **THEN** 漂移组十值、契约组**十二值**、`checks` 由两组 `ALL` 拼出为 **22 值**；`apiConstructorDeclared` / `apiRefMissing` / `schemaMissing` 三词在报告与语料内零命中；`apiUnfulfilled` / 新 `apiMissing` / 三协议判据逐名在场

#### Scenario: outsidePath 无痕换代

- **WHEN** 审阅一份含结构诊断的报告 JSON 与 `DiagnosticKind::ALL`
- **THEN** 结构诊断条目 `kind = "outsidePath"`（含 `path` / `entry` / `api` 三字段越界，message 点名字段）；`entryOutsidePath` 在 crate / bindings / 前端三处零命中；`DiagnosticKind::ALL` 长度 **14**（本变更新增 `multipleElementsInFile` / `misfiledElement` / `relationNotOwned` 三条，除 `outsidePath` 外的旧名与相对序不变）

#### Scenario: 报告 version 不随词表换代

- **WHEN** 对照改动前后的报告 JSON 键集
- **THEN** 键集逐字相同（`apiFindings` 的 `kind` / `category` 取值面随 12 值词表换代）；`version` 仍为 5；`modelHash` 随模型字节变化

### Requirement: 资产哈希（assets_hash）与报告 modelHash 的分工

判定域 SHALL 另提供一份**资产哈希** `assets_hash(root) -> String`（`archi::drift` 公开面），用于回答「本轮会话前后架构资产有没有变」这类消费侧问题（当前唯一消费者 = 引擎收口自检）：

- **覆盖面 SHALL 为三类架构资产（本变更换面）**：模型声明（`models/**/*.toml`）、契约资产（`models/**/*.md`）、契约 schema 存量（`models/**/*.schema.json`）。路径 SHALL 经 `foundation::layout` 派生，MUST NOT 行内字面量。**模型与文档同目录伴生**——`collect_assets` 的 keep 判据加 `.toml`（否则模型改动不进 `assets_hash`，收口自检漏检）。
- **累加口径 SHALL 与 `model_hash` 同构**：按**相对路径排序**后逐文件累加「文件名 + 字节」，输出 `sha256:` 前缀的十六进制摘要——同一份盘面必得同一值，与文件遍历顺序 / 文件系统时间戳无关。
- **与 `modelHash` 的分工封闭**：报告字段 `modelHash` SHALL 继续只覆盖 `models/**/*.toml`（换面，口径同构）；`assets_hash` MUST NOT 被写进报告、MUST NOT 取代 `modelHash`、MUST NOT 被用作缓存失效依据（本期零缓存）。
- **零写盘、零 spawn**：本函数只读盘，不落盘、不触发 git。
- **稳定与容错**：目录 / 文件缺失 SHALL 按「不参与累加」收敛（冷启动合法，MUST NOT 报错）；单文件读取失败 SHALL 以空字节参与。

#### Scenario: 三类资产各改一处即变

- **WHEN** 在固定盘面上依次①改任一 `models/**/*.toml` 一个字节、②改任一 `models/**/*.md`、③改任一同级 `*.schema.json`
- **THEN** 三种改动各自使 `assets_hash` 变化；未改动时连续两次调用（含跨进程重启）返回值逐字相同

#### Scenario: 与 modelHash 面不同

- **WHEN** 只改契约 md（`models/**/*.md`）而不动任何模型 toml，分别取报告 `modelHash` 与 `assets_hash`
- **THEN** `modelHash` 逐字不变（既有口径），`assets_hash` 变化——两者覆盖面差异即本条的存在理由

#### Scenario: 空域与缺目录

- **WHEN** 在无 `models/` 的空观察根上调用
- **THEN** 返回确定的摘要串（缺失按不参与累加），零错误、零 panic

### Requirement: 单文件哈希（写面乐观锁粒度）

判定域 SHALL 另提供两个**单文件粒度**哈希函数（`archi::drift` 公开面）：`file_hash(path) -> String`（读盘后累加）与 `file_hash_of(path, content) -> String`（字节由调用方给出）。用途单一是写面乐观锁——`plan_*` 以 `file_hash` 校验 `expect`、以 `file_hash_of` 填 `ModelWrite.hash`（写面语义归 `desktop-archi-model`）：

- **零第二份实现**：两者 SHALL 经既有私有 `hash_files` 累加 helper（按给定序逐文件累加「相对路径 + 空字节 + 字节 + 空字节」，输出 `sha256:` 前缀的十六进制摘要）；MUST NOT 另写一份 Sha256 拼装，`hash_files` 的**可见性不放宽**（仍是私有 helper）。
- **覆盖面封闭**：本组只覆盖**单个文件**；报告字段 `modelHash` SHALL 继续只覆盖 `models/**/*.toml`，`assets_hash` SHALL 继续覆盖三类架构资产（`models/**/*.toml` + `models/**/*.md` + `models/**/*.schema.json`），两者口径逐字不变。两个新函数 MUST NOT 被写进报告、MUST NOT 取代 `modelHash` / `assets_hash`、MUST NOT 被用作缓存失效依据（本期零缓存）。
- **可比性边界**：文件名参与累加 ⇒ 单文件值**与目录粒度值（`modelHash` / `assets_hash`）数值不可比**（异名同内容两文件得不同值，同内容不同路径亦然）。唯一可比对象是「同一路径的前后取值」；消费面 MUST NOT 断言本组值与 `modelHash` / `assets_hash` 相等，文档与测试口径都按此写明。
- **写后等价锚**：`file_hash_of(file, content)` SHALL 逐字等于「把 `content` 落盘到 `file` 后 `file_hash(file)`」的返回值——写面把该值作为 `ModelWrite.hash` 交付，使调用方能把它直接作为下一次 `expect`（TOCTOU 闭环的前提）。删除臂没有写后哈希（响应 `hash = null`），不适用本条。
- **稳定与容错（沿用资产哈希条）**：同一份字节必得同一值，与文件系统时间戳无关；单文件读取失败 SHALL 以空字节参与累加（宁可哈希变化，MUST NOT 让消费侧因 IO 抖动失败）。纯读盘、零写盘、零 spawn。

#### Scenario: 形态与同盘稳定

- **WHEN** 对同一模型文件连续两次调用 `file_hash`，随后改动该文件一个字节再调一次
- **THEN** 前两次返回值逐字相等且形态为 `sha256:` + 64 位小写十六进制；第三次取值变化——同一路径上「值 != 上次值」即「文件已变」的判据成立

#### Scenario: 写后等价锚成立

- **WHEN** 取任一 `plan_*` 产出的 `content` 与 `hash`，用 `file_hash_of(file, content)` 独立重算，再把 `content` 落盘到 `file` 后调 `file_hash(file)`
- **THEN** 三次取值逐字相等（`hash` == `file_hash_of` == 落盘后的 `file_hash`）；把该值作 `expect` 再调一次 `plan_*` 返回 `Ok`——「写后新值 → 下一次乐观锁」闭环成立

#### Scenario: 不可与目录粒度哈希互比

- **WHEN** 对同一文件分别取 `file_hash`、含它的 `assets_hash(root)` 与报告 `modelHash`；另对两个异名同内容的文件各取 `file_hash`
- **THEN** 三者只共享 `sha256:` 前缀，数值 MUST NOT 被判等；两个异名同内容文件的 `file_hash` 亦不相等（文件名参与累加）——可比性边界由该条钉住

#### Scenario: 零独立拼装

- **WHEN** 审查 `crates/core/archi/src/drift/mod.rs` 与写面消费者 `crates/core/archi/src/edit/`
- **THEN** 全仓只有一处累加实现（`drift::hash_files`，仍为私有）；`edit/` 内零 `Sha256` / `sha2` 字面；`model_hash` / `assets_hash` / `check` 的实现逐字不变（仅收面路径换 `models/**/*.toml`）

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/drift/mod.rs` | 判定域（收面换面） | `model_files()` / `model_hash()` 扫 `<archi_models_dir>` 下递归 `*.toml`；`collect_assets` 的 keep 判据加 `.toml`（三类：`.toml` / `.md` / `.schema.json`）；`check` / `api_buckets` / 两桶对账实现逐字不变 |
| `crates/core/archi/src/drift/report.rs` | 报告词汇 | `DiagnosticKind` 14 类的报告面引用随 `dto.rs` 同批；报告字段面与 `REPORT_VERSION = 5` 零改动 |
| `crates/infra/agent/src/sdk/preclose.rs` | 收口自检（见 desktop-archi-agent） | `touched` 单前缀 `models/**`；`assets_hash` 比对语义不变 |
| `crates/core/archi/tests/`（drift golden） | 金样 | 22 份含 `modelHash` 的 golden 按新收面重生（`DESKTOP_GOLDEN_REWRITE=1`） |

### Function: 哈希与收面

| 项 | 变化 | 描述 |
|---|---|---|
| `drift::model_files` / `model_hash` | 改 | 收面 `models/**/*.toml`（递归、repo 相对路径序）；`modelHash` 口径同构 |
| `drift::assets_hash` | 改 | keep 判据加 `.toml`（模型与文档同目录） |
| `drift::file_hash` / `file_hash_of` | 零改动 | 单文件粒度不变 |
| `drift::check` | 零改动 | 判定单点不变 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 报告 JSON 字段面 / `version` | 逐字不变（`modelHash` 值随收面变化） |
| 架构域看护配置 `config.json` | 零改动 |
