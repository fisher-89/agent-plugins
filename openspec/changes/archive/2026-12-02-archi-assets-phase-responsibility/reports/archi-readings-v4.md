# 全量检查读数（`version 4` 口径）

> 观察根：仓库根 `D:\Projects\.worktrees\wps-claude-plugin\archi-assets-phase-responsibility`（`change = null`）。
> 生成方式：判定纯函数 `archi::drift::check`（命令面 / 门禁 runner / agent 工具同一实现），一次全仓扫描。
> 本文件只留痕读数，**不是**判据语料：crate 语料里 MUST NOT 硬编码这些值。

## 一 · 首跑读数（逐 kind）

| 维度 | 读数 |
|---|---|
| `version` | **4** |
| `status` | **warnings** |
| `passed` | **true**（`errors` 空 ∧ 结构错空 ∧ 零 `error` 档判据） |
| `model.elements` / `model.relations` | 54 / 127（模型零 delta） |
| `model.byGate` | `strict 0` / `warn 0` / `off 54`（事实投影，零定级语义） |
| `model.structuralErrors` / `model.warnings` | 0 / 0 |
| `scan.scannedFiles` | **432** |
| `scan.excluded` | **361**（默认 13 条 + `config.exclude` 的 `openspec/**`，规则逐条留痕不变；本次 +1 为新增 `drift/fact_test.rs` 命中 `**/*_test.rs`） |
| `scan.matched` | **48** 个元素（归属面全量放开后由 0 转全量） |
| `scan.unmatchedFiles` | **2**（真无主：`.claude/skills/redb/src/main.rs`、`packages/desktop/vite.config.ts`） |
| `scan.unresolved` | **0** |
| `errors[]` | **0** |
| `warnings[]` | **92** = `unfulfilledDeclaration` **50** + `undeclaredDependency` **42** |
| `suppressed[]` | **1**（`Desktop.Views.Changes.Agent → Desktop.Components.Ui`，`via = config`，reason 见 `config.json`） |
| `apiFindings[]` | **80** = `docMissing` **35** + `schemaMissing` **33** + `apiUndeclared` **12** |

`apiFindings` 的分母与构成自洽：`path` 非空元素 **48** = 13（文档 + 接口都在盘）+ 33（`api = declared` 而接口定义缺）+ 2（`api = none`，不进 `schemaMissing`）；`docMissing` 35 = 48 − 13。

## 二 · 与基线报告（`reports/archi/20261201T1738092987153Z.json`，`version 3`）的差额

| 项 | 基线 | 本次 | 差额解释 |
|---|---|---|---|
| `scan.matched` | 0 | 48 元素 | **归属面放开**（`gate = off` 不再排除归属）：命中即入 `matched[]`，这是 ② 与 ① 能被看见的前提 |
| `scan.unmatchedFiles` | 431 | 2 | 432 份文件中 430 份被元素认领；残余 2 份为真无主（无元素 `path` 覆盖） |
| `scan.scannedFiles` | 431 | 432 | 工作树在基线时点之后多出 1 份可扫源文件（本变更新增的 `drift/fact.rs`），非判据变化 |
| `scan.excluded` | 360 | 361 | **排除规则零改动**（默认 13 条 glob + `config.exclude`）；+1 为新增 `drift/fact_test.rs` 命中 `**/*_test.rs`，逐条账目不变 |
| `warnings[]` | 0 | 92 | 新增两个来源：**②** `undeclaredDependency` 42（P2 恒 warn——归属面放开后才可对账）、**①** `unfulfilledDeclaration` 50（P3 家族，全部落在「依赖事实取不到」降级档） |
| `errors[]` | 0 | 0 | **0 假 Err**：50 条 ① 全为后端 Cargo 清单派生边 ⇒ 引入方零跨元素 import 事实 ⇒ 降级 warn（`message` 逐条点名「依赖事实取不到」） |
| `suppressed[]` | 0 | 1 | 存量 ① 的残余 1 条按 `config.ignore` + reason 豁免（唯一引用点只在测试文件，扫描面看不见） |
| `apiFindings[]` | 35（全 `docMissing`） | 80 | `docMissing` **35 逐条不变**（文档债零漂移）；新增 `schemaMissing` 33（P4 新建判据）+ `apiUndeclared` 12（`off → warn`，12 个元素各 1 条，无逐元素重复） |
| `observations[]` | 51 | **字段离场** | 观察桶退役，`unfulfilledDeclaration` 两档改由 `errors[]` / `warnings[]` 承载 |

## 三 · 口径说明（读数可解释性）

- **② 的 42 条**：全部来自前端 `import` 证据（`matched[]` 放开后被看见的真实跨元素引用）。它们属 P2「有实现无声明」——恒 `warn`，**不阻断**门禁；读数留痕在此，MUST NOT 为降噪把它改回观察桶。
- **① 的 50 条**：等于全部后端关系数（Cargo 清单派生边）。这批边在扫描面上零跨元素 `import` 事实 ⇒ 判据降为 `warn`「依赖事实取不到」（本仓已接受的过渡态，`message` 逐条点名）。前端 1 条由 `config.ignore` + reason 豁免并留痕。
- **`apiUndeclared` 12 条**：完备性判据转 `warn` 后的首日读数，每元素至多一条（12 个元素、12 条），落 `contract` 分组。
- **`schemaMissing` 33 条**：`api = declared` 而接口定义不在盘。补一份空 schema（`$defs {}` + `properties {}`）即视为「已声明的留白」，该条消失且零新增。

## 四 · 幂等与成本

- 同一 root 连跑两次：报告除 `timestamp` 外**逐字段相同**（`modelHash` 亦相同——模型零字节改动）。
- 全仓扫描（432 可扫文件）在本机一次完成，判定纯函数零子进程；release p95 ≤ 3 s 的性能锚由测试相位取证。

## 五 · 文档算术核对（第二轮回退）

- 五处一致；实测 32 · 26；432 · 361 · 2（逐相位 `[4,2,4,2,4,3,2,1,1,9]` / `[4,2,4,2,3,2,9]` 与 `phase_table.rs` 两个 static 的步数逐条对齐；`432 + 361 = 793` 份源文件、`432 − 2 = 430` 份被元素认领；本轮回退零源码返工，`openspec/specs/**` 零改动）。
