# 落地后读数（element-root-uniqueness · AC-13）

> 依据：`proposal.md` 的 AC-13 / `design.md` 的「零存量红」头段。
> 用途：本变更把 `ambiguousOwner` 由 P2（`warn`）改判 P1（`error`）之后，**首跑读数必须是零新增红**——这份留痕记录「为什么是零」，并把「本相位读数」与「门禁首跑」两列并列（后者待门禁首跑核对）。
> 边界：本节数字 MUST NOT 被读成 crate 语料（`cargo test` 的断言面不承载盘面读数）。

## 一 · 判据面实测（模型直读，非判定面运行）

`.dev-team/architecture/graph/model/*.toml` 逐段读：

| 读项 | 实测 |
|---|---|
| 元素 / 关系 | 54 / 127 |
| `path` 条目总数 | 52（33 目录型 + 19 文件型） |
| 归一后唯一根 | 52 |
| **重复根** | **0 处** |
| 归一后父子嵌套 | 60 对（故「前缀嵌套不报」是必须的口径，不是可选） |
| 多 `path` 元素 | `Desktop.Shell` 5 条（存量常态，故判据必须逐条入表且同元素内部重复不得误报） |

结论：`duplicate_root` 在本仓给出**空表** ⇒ ①「写面第 6 条判据」零存量命中、②「生成前置闸」零存量 `Err`、③`ambiguousOwner` 的升档零存量红。**零迁移**。

## 二 · 首跑读数

口径：全量检查（判定入口 / `ArchiCheck` 步）一次 + `archi_api check` 一次，在同一工作树上。
「本相位读数」列取自本相位收口时的一次只读自查（`archi_drift` 的 summary / `archi_api check`）；
「门禁首跑」列留给门禁首跑核对——两列不一致时以门禁首跑为准（本相位自查跑的可能是较旧的工具构建，
其 `scan.matched[]` / `status` 口径落后于 HEAD）。

| 格 | 期望 | 本相位读数 | 门禁首跑 |
|---|---|---|---|
| `ambiguousOwner` 条数 | 0（重复根 0 处；成因 2 不存在——本仓无同主干的目录型 / 文件型根对） | **0** | 待回填 |
| `errors[]` 组成 | 空（既有 `unfulfilledDeclaration` / `unusedDeclaration` 也零，见设计头段读数） | **空** | 待回填 |
| `warnings[]` 组成 | 空 | **空** | 待回填 |
| `apiFindings[]` 组成 | 35 条，全 `docMissing`（`warn` 档，不进 `passed`） | **35 条，全 `docMissing`**（`bySeverity`：`error` 0 / `warn` 35） | 待回填 |
| `status` | `warnings`（零 `errors`、零结构错、`apiFindings` 非空且无 `error` 档——HEAD 的 `derive_status` 口径） | `clean`（本相位工具构建的旧口径：`status` 不读 `apiFindings`） | 待回填 |
| `passed` | `true`（三合取：`errors` 空 ∧ 结构错空 ∧ 零 `error` 档判据） | **`true`** | 待回填 |
| `modelHash` | 与本变更前逐字相同（零模型字节改动；`version` 仍为 4） | `sha256:16b697f634bca93a9906398d9d1eceba018e8e007e84fd524d338226812e210d`（与 `reports/archi/` 既有报告同值） | 待回填 |
| `archi_api check` 三类差异 | `mismatched` / `orphaned` / `missing` 全空（零导出变化 ⇒ 生成物逐字节不变） | **三类全空**（`artifacts.enabled = true`） | 待回填 |

## 三 · 变化方向（为什么只可能是零）

- 换桶只改「`ambiguousOwner` 落哪个数组」，**不改任何一条既有条目的 `kind` / `message` / `occurrences`**——本仓该类条目数为 0。
- 聚合只在「同一候选集有 N 个文件」时把 N 条并成 1 条 + N 个 `occurrences`；本仓无此类候选集，故报告字节不变。
- 生成前置闸只在「跨元素同根」时 `Err`；本仓 0 处，故 `workspace_render` 的应生成集逐字节不变（AC-8 的「生成物零 diff」由此成立）。
- 反馈取段改判据后文本可能变化（旧实现把只含 `pathNotFound` 的报告指到拓扑段）——本仓 `warnings[]` 为空，故四态中只落在「登记段由 `apiFindings` 命中」这一态，与实测一致；变化方向唯一：把登记类判泛指回登记段。
