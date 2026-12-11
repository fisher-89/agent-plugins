# desktop-archi-drift Specification（delta: archi-graph-agent-tools）

## Purpose

给模型面**补一条无声组合的告警**：`api = declared` 且 `path` 为空的元素（schema 在盘也只是「在盘但从未被读取」），此前整条链路没有一处读它（`load_contracts` / `check` / `render` 三处都以 `path` 非空为前提，而 `noPath` 又豁免 `composite`）——新增 `modelWarnings[]` 一类 `apiWithoutPath`，与 `noPath` 并列、恒 `warn`、不进 `passed`。**本仓实有 6 例**（6 个 `composite` 全无 `path`，`ApiStatus` 缺省即 `declared`），且七份判定语料里凡 `path` 为空的元素各产一条，故它不是「构造用例才见」的判据——**抬 `error` 会让 `passed = false` 恒定、流程开相即失败**（见 proposal R7）。判据面（`apiFindings` 的成因集、档位、`passed()` 三合取）**零改动**；本批不新增 `apiFindings` 成因、不动 `desktop-archi-api-check`。

## ADDED Requirements

### Requirement: 无 `path` 的声明接口面诊断（`apiWithoutPath`）

`archi::drift` 的模型诊断段 SHALL 新增一类条目 `apiWithoutPath`，与 `noPath` 并列产出于 `model.warnings[]`：

- **判据恰两条**：`element.api == Declared` **且** `element.path.is_empty()`。MUST NOT 引入第三条判据（不判 `kind`、不判 schema 是否在盘作门槛——`message` 里点名 schema 路径的盘面事实即可）。
- **对所有 `kind` 一致产出**：`package` / `module` 的该组合此前只有 `noPath`（只说「缺 `path`」，没说「接口面无人验」），`composite` 的该组合此前**零告警**——新条目 MUST NOT 被 `noPath` 的 kind 分档继承。
- **落点与档位**：条目 SHALL 落在 `model.warnings[]`（`drift/mod.rs` 的 `model_warnings` 构造段），档位恒 `warn`——MUST NOT 进 `errors[]`、MUST NOT 进 `apiFindings[]`、MUST NOT 影响 `passed` 与 `status`（`passed` 的三合取形状逐字不变）。
- **`occurrences` 粒度按元素**：恰一条——`file` 为该元素的 schema 派生落点（`api::paths::schema_rel`），`line = 0`（该判据无具体行可指）。`noPath` 的 `occurrences` 为空数组（无命中点），两者的聚合粒度都停在元素级、MUST NOT 铺开到逐行。
- **`message` 三要素**：① 点名元素 FQN 与 `kind`；② 说明「接口面不在任何判据射程」（`load_contracts` / `check` / `render` 都以 `path` 非空为前提）；③ 说明「`schema` 在盘但从未被读取」（带该元素的 schema 派生路径）。
- **报告 `version` 零递增**：`model.warnings` 是既有字段，新增的是**条目类别**而非字段面 ⇒ `version` 仍为 `4`；消费方对未知 `kind` 沿用开放词表纪律。
- **工具面出口**：该条目随 `archi_check` 的 `modelWarnings[]` 原样出线（含 `kind` / `from` / `message` / `occurrences`）——工具面 MUST NOT 为它单开字段或计数位。

#### Scenario: composite 的无声组合被点名

- **WHEN** 构造一个 `kind = composite`、`api = declared`、`path` 为空、`<叶段>.schema.json` 在盘的元素并跑一次检查
- **THEN** `model.warnings` 含一条 `kind = "apiWithoutPath"` 条目：`from` 为该 FQN、`message` 点名「接口面不在判据射程」与「schema 在盘但从未被读取」、`occurrences` 为该元素一条；`noPath` **不**产出（`composite` 豁免）；`passed` 与 `status` 不受影响

#### Scenario: 与 noPath 并列而不互相顶替

- **WHEN** 构造一个 `kind = module`、`api = declared`、`path` 为空、schema 在盘的元素并跑一次检查
- **THEN** `model.warnings` 同时含 `noPath` 与 `apiWithoutPath` 两条，各带自己的 `message`（前者只说缺 `path`，后者说接口面无人验）；`apiWithoutPath` 的 `occurrences` 恰一条（schema 派生落点 + `line = 0`）、`noPath` 的为空数组，两者都停在元素级；删掉任一条即测试红

#### Scenario: 不进 passed 与判据面

- **WHEN** 一份报告除该条目外零 `errors`、零结构错、零 error 档 `apiFindings`
- **THEN** `passed = true`、`status = warnings`；条目不出现在 `errors[]` 与 `apiFindings[]`；`ArchiApiFindingKind` 的十一值集逐字不变；漂移词表侧 `ArchiDriftKind` 由 master 的九值（含消费侧种类对账带入的 `globImport`）扩为**十值**（`apiWithoutPath` 插在 `globImport` 之前、`globImport` 恒末位）、`drift_fix_scope` 由九行扩为**十行**（`apiWithoutPath` → `FixScope::Path`），`FixScope` 仍九值（见「报告结构与 status 五值」）

## MODIFIED Requirements

### Requirement: 报告结构与 status 五值

检查 SHALL 产出单一报告结构（全仓模式唯一），字段面 SHALL 覆盖：

```jsonc
{
  "version": 4,                        // 字段面零变化 ⇒ 版本不动
  "timestamp": "2026-12-01T08:31:12Z",
  "root": "/abs/path",
  "change": "archi-model-path-entry",   // 无 change 上下文（命令面）时为 null
  "modelHash": "sha256:…",             // graph/model/*.toml 聚合哈希

  "model": {
    "elements": 54, "relations": 127,
    "byGate": { "strict": 0, "warn": 0, "off": 54 },   // 事实投影，零定级语义
    "structuralErrors": [ … ],        // 读存量模型遇错也照录（含 entryOutsidePath / duplicatePath）
    "warnings": [ … ]                 // pathNotFound / noPath / apiWithoutPath
  },
  "scan": { "scannedFiles": 432, "excluded": [ … ], "unmatchedFiles": [ … ],
            "matched": [ … ], "unresolved": [ … ] },
  "errors":   [ { "kind": "unfulfilledDeclaration", "from": …, "to": …,
                  "gate": "off", "occurrences": [ … ] } ],   // P1（结构诊断）与 P3 的 Err 档
  "warnings": [ { "kind": "undeclaredDependency", … } ],     // P2 / P4 / 判不了 / noPath / 两条范围判据
  "suppressed": [ { "from": …, "to": …, "via": "config|inline", "reason": …, "file": …, "line": … } ],
  "apiFindings": [ { "kind": "schemaMissing", "category": "schema", "element": …,
                     "target": null, "message": …, "occurrences": [ … ] } ],
  "status": "warnings"                 // clean | errors | warnings | noChanges | skipped
}
```

- **`status` 五值封闭**：`clean`（有扫描、`errors` / `warnings` / `apiFindings` 全空）、`errors`（`errors[]` 非空 **或** 结构错 **或** `apiFindings` 含 `error` 档）、`warnings`（零 `errors`，且 `warnings[]` 非空 **或** `apiFindings` 非空且无 `error` 档）、`noChanges`（无文件可判）、`skipped`（无模型）。`skipped` 与 `noChanges` MUST NOT 被呈现或消费为「通过」。
- **推导序不变**：`skipped` → `errors` → `noChanges` → `warnings` → `clean`；按此序 `status == errors ⟺ passed == false` SHALL 恒成立。
- **`passed` 判据**：`errors` 空 ∧ `model.structuralErrors` 空 ∧ `error` 档 `apiFindings` 空（三合取形状不变）。`warn` 档的任何条目 MUST NOT 影响 `passed`；两条范围判据（`siblingOverlap` / `ancestorContainment`）恒 `warn`、永不进 `passed`。
- **`occurrences` 聚合**：同元素对的全部命中点聚合在一条记录内（按 `(from, to)` 聚合，逐条带 `file` / `line` / `specifier` / `typeOnly`），不按行铺开。**无元素对的条目**，其聚合粒度按判据自身的事实单位：`noPath` 按元素、`pathNotFound` 按单条 `path`、`siblingOverlap` / `ancestorContainment` 按**元素对**（每条带双方 FQN 与两条范围）——MUST NOT 退化成按文件铺开。原 `ambiguousOwner` 的「按候选集聚合」口径随该 kind 退役，MUST NOT 保留空壳。
- **`suppressed` 必留痕**：豁免不等于不存在——保留被抑制条目 + 理由 + 来源，豁免了什么才可审计。
- **`modelHash`**：`graph/model/*.toml` 聚合哈希（文件名 + 字节累加，不含父目录），取数面与用途**沿用基线**；本批**零模型字节改动**（零元素、零边、零 `kind` / `entry` / `path` 改动）⇒ 未改模型时两次运行的 `modelHash` 相同，MUST NOT 把「随本批必变」写成验收口径。
- **词汇封闭且单点**：报告自带**三组**封闭词汇——`status`（五值）、漂移条目 `kind`（**十值**：`undeclaredDependency` / `undeclaredApi` / `pathNotFound` / `noPath` / `unfulfilledDeclaration` / `unusedDeclaration` / `siblingOverlap` / `ancestorContainment` / **`apiWithoutPath`** / **`globImport`**；`ALL` 十值，四类新值与既有值序逐位不变、`ambiguousOwner` 净删除）、契约判据 `kind`（`ArchiApiFindingKind` **十一值**）。报告词汇 MUST NOT 复用既有 DTO 词汇：`DiagnosticKind`（结构诊断十一类）与 `EdgeMark` / `NodeMark`（画布标记）语义面各不相同。
- **`version`**：报告结构版本号 SHALL 走显式兼容说明（`1` 无 `apiFindings`；`2` 有该字段但 `status` 不读它；`3` 纳管口径进 `status`；`4` 移除 `observations` 并将 `ArchiObservationKind` 并入漂移词汇组）。**本变更零版本递增**：漂移 `kind` 的增删是**词汇面**变化（九值 → **十值**），报告字段面逐字不变 ⇒ `version` 仍为 `4`；消费方对未知 `kind` 的处理沿用开放词表纪律（前端 chip 由数据聚合、空组不渲）。**词汇面扩一值的绑定面后果**：`ArchiDriftKind` 派生 `specta::Type` 且经报告出线 ⇒ `bindings.ts` / `bindings.zod.ts` 的该 union 恰追加 `"apiWithoutPath"`（`"globImport"` 由 master 的消费侧种类对账同批带入），生成物经 `bindings:export`、MUST NOT 手编；前端 `ARCHI_DRIFT_KINDS` 与「十值」断言同批随动——**这是本变更唯一被裁决接受的绑定面 diff**，零新增 DTO 类型、零新增命令。
- **处置层是进程内派生态，不进报告**：`FixScope`（**九值**：`elementExists` / `kind` / `hierarchy` / `relation` / `relationApis` / `path` / `entry` / `schema` / `doc`——枚举本身零增删，删的是映射行）与 `FixTarget`（二值）SHALL 落在 `drift/report.rs`——**零 `Serialize`、零 `specta::Type`、零绑定、零报告 JSON 键**。派生 SHALL 走两张薄壳 `drift_fix_scope(ArchiDriftKind)`（**十行**：`siblingOverlap` / `ancestorContainment` / `apiWithoutPath` 归 `Path`，`globImport` 归 `Relation`）与 `api_fix_scope(ArchiApiFindingKind)`（十一行）。**本枚举 MUST NOT 表达相位**。
- **`scan` 三面按条目级账目验收**（逐字沿用）：`scan.scannedFiles` / `scan.unmatchedFiles[]` / `scan.excluded[]` 是事实面的直接投影；归属面（含 `.i` 生成物的 entry-keyed 归属）**沿用基线口径**、本批零改动 ⇒ 本批若断「判定面零变化」，仍 SHALL 按**条目级账目**（三面逐条对拍）给出，MUST NOT 用计数相等充当证据。

#### Scenario: 五值可辨

- **WHEN** 分别以「零模型」「有模型但零可判文件」「零读数组件」「仅 warn 档违例」「存在 P3 / P1 的 error 档违例」构造五次检查
- **THEN** `status` 依次为 `skipped` / `noChanges` / `clean` / `warnings` / `errors`；`skipped` 与 `noChanges` 的报告 `errors` 均为空且不带任何「通过」语义字段

#### Scenario: 报告词汇与 DTO 词汇互不混用

- **WHEN** 审查报告 `kind` 词汇与 `desktop-archi-model` 的 `DiagnosticKind` / `EdgeMark` / `NodeMark`
- **THEN** 各词汇组各自单点定义、互不复用；报告结构模块为 `status`、漂移条目与契约判据各持一份 `ALL` 常量；`ambiguousOwner` 在漂移组零命中（**十值**）

#### Scenario: 处置层零线面

- **WHEN** 审查 `drift/report.rs` 的 `FixScope` / `FixTarget` 与报告 JSON
- **THEN** 两者无 `Serialize` / `specta::Type` 派生、在 `src/types/generated/**` 与绑定注册表零命中、在任何报告 JSON 里零键；`FixTarget::ALL` 恰二值并与 `as_str` 双向对拍；`drift_fix_scope` 的十行与 `ArchiDriftKind::ALL` 十值逐值相等（新增 kind 未补映射即编译期红；`globImport` → `Relation`）

#### Scenario: modelHash 随模型变化

- **WHEN** 修改任一 `graph/model/*.toml` 字节后重跑（本批零模型字节改动，故以临时改动构造这一例）
- **THEN** `modelHash` 变化；未修改模型时两次运行的 `modelHash` 相同（本批的常态即此分句：模型未改，两跑逐字相同）

#### Scenario: apiFindings 并列而不混装

- **WHEN** 报告同时含 1 条 `warnings` 与 38 条 `apiFindings`（全部 `docMissing`，且这些元素均无派生文档）
- **THEN** `warnings` 仍只 1 条、`status = warnings`、`passed` 不受这 38 条影响；两类条目不互相出现

#### Scenario: 依赖 API 面不新增报告字段

- **WHEN** 审查含 `undeclaredApi` 与 `unusedDeclaration` 的报告 JSON
- **THEN** `errors[]` / `warnings[]` 的条目键集与不含二者时逐字相同（`kind` / `from` / `to` / `gate` / `message` / `occurrences`）；多出的名字只出现在 `message` 内；`version` 为 4

#### Scenario: schema 在案的判据按档位抬 status

- **WHEN** 报告 `errors` 为空、`warnings` 为空，`apiFindings` 含一条属于「schema 在案、元素有代码」元素的 `apiMissing`（`error` 档）
- **THEN** `status = errors`、`passed = false`；而同元素只含一条 `apiEntryMissing`（`warn` 档）时 `status = warnings`、`passed = true`

#### Scenario: 观察项字段离场

- **WHEN** 审阅任一 `version = 4` 报告的键集
- **THEN** 零 `observations` 键；`errors[]` 的 `kind` 取值面含 `unfulfilledDeclaration` / `unusedDeclaration`；`ArchiObservationKind` 在 crate、bindings、前端三处零命中；`ArchiDriftKind::ALL` 长度恰 **10**

#### Scenario: 两份资产的读书与状态词的互动

- **WHEN** 报告含 35 条 `docMissing` + 33 条 `schemaMissing`、零 `errors`、零结构错
- **THEN** `status = warnings`、`passed = true`；把其中任一元素补全两份资产后两条各减一，`status` 仍 `warnings`

#### Scenario: 词汇面扩一值带动绑定恰一值

- **WHEN** 执行 `bindings:export` 并比对 `bindings.ts` / `bindings.zod.ts` 与前端断言
- **THEN** `ArchiDriftKind` 的 union 与 `ArchiDriftKindSchema` 恰为十值：`"apiWithoutPath"` 与 `"globImport"` 追加在两条范围判据之后（前八值序逐字不变）；`src/lib/ipc.test.ts` 的 `ARCHI_DRIFT_KINDS` 与「十值」断言同批随动；`bindings.zod.check.ts` 与命令清单零 diff、零新增 DTO 类型、`PairFacts` / `EdgeReport` 零绑定键（工具线面不进 IPC）；生成物 MUST NOT 手编


## Module Contract

### `Backend.Core.Archi`（`./packages/desktop/src-tauri/crates/core/archi/`）

| 项 | 变化 | 描述 |
|---|---|---|
| `src/drift/mod.rs`（`model_warnings` 构造段） | 改 | 与 `noPath` 并列加一类 `apiWithoutPath`（判据 `api == Declared && path.is_empty()`，恒 warn、`occurrences` 按元素、`message` 三段式）；报告字段面零变化、`version` 仍 4 |
| `src/drift/*_test.rs` | 改 | 两条构造用例：`composite` + `declared` + 空 `path` 出条目；`module` 同组合同时出 `noPath` 与 `apiWithoutPath` |
| `tests/vocabulary_test.rs` · `tests/corpus/drift/expected/*.json`（金样） | 改（测试面随动） | 漂移词汇 `ArchiDriftKind` 九值 → 十值断言（`apiWithoutPath` 与 `globImport` 追加在既有值之后、前八值序不变）；五份漂移金样追加 `apiWithoutPath` 条目（无 `path` 的 `declared` 元素） |
| 报告结构 / 判据面 | 零改动 | `ArchiDriftReport` 字段面、`status` 五值、`passed` 三合取、`FixScope` / `FixTarget` 与 `apiFindings` 成因集逐字不变 |

### `Backend.Infra.AgentRuntime`（`./packages/desktop/src-tauri/crates/infra/agent/`）

| 项 | 变化 | 描述 |
|---|---|---|
| `src/sdk/archi_drift_view.rs`（`check_problems`） | 零消费改动 | `modelWarnings[]` 已全量出线（含 `kind` / `from` / `message` / `occurrences`），新条目无需新增投影分支 |

### `Desktop.GeneratedBindings`（`./packages/desktop/src/types/generated/`）

| 项 | 变化 | 描述 |
|---|---|---|
| `bindings.ts` | 改（生成物） | `ArchiDriftKind` union 扩为十值（`"apiWithoutPath"` 与 master 带入的 `"globImport"` 均在末两位，前八值序不变）；经 `bindings:export` 重生成，MUST NOT 手编 |
| `bindings.zod.ts` | 改（生成物） | `ArchiDriftKindSchema` 同步十值；`bindings.zod.check.ts` 零改动；`PairFacts` / `EdgeReport` 的 `nameBlind` 不进绑定面（工具线面） |

`Desktop` 的 `src/lib/ipc.test.ts`（`ARCHI_DRIFT_KINDS` 与「十值」断言、union 与 zod literal 逐值相等锚）是同一随动的前端守卫，按**窄例外**登记（见 proposal「禁止修改模块」的 `Desktop` 行）；该模块其余文件零改动。
