# 提案: archi-graph-agent-tools

> **变更**: archi-graph-agent-tools（explore 标题「架构图 Agent 工具升级：工具面重新分工」）
> **日期**: 2026-12-08
> **状态**: draft（requirement 轮；explore 的六项未决与新增一项均已裁决，本稿只收口范围）。**回溯重做一轮**：AC-5 改「预算内逐条」、AC-12 改「两处经裁决的随动」、`### 禁止修改模块` 的 `Desktop` / `Backend.Infra.ArchiRuntime` 立窄例外、`### 涉及模块` 的 Archi 行按 8 op / 36 `$defs` 重写——四处此前与实测 / 裁决互斥，现与清单、禁令、契约三方对齐。**再一轮（口径收口）**：`desktop-archi-drift` 的 MODIFIED 段三处从已归档基线（`archi-model-path-entry`）逐字继承的「本变更」陈述改为 change-neutral（模型字节与归属面沿用基线、本批零模型字节改动），AC-3 的 `### 无归属` 引用改为 `matches[]` 中 `element = null` 的条目——前者与本批零拓扑（「不含」⑤）及 AC-12 互斥，后者指向一个不存在的段名。**第三轮（测试面口径）**：AC-12 原「测试面 diff 仅 AC-9 所列三处」与五份 delta spec 的 `## Module Contract` 互斥——`desktop-archi-agent` 要求 `dto_test` / `*_test` 与 `sdk/*_test` 改、`desktop-archi-drift` 要求 `drift/*_test` 与 `ipc.test.ts` 随动、`desktop-agent-execution` 要求 `sdk/*_test` 改、`desktop-archi-model` 要求 `dto_test` 改——改为「测试面 diff 限于『变更范围』两表已声明的随动，清单外零 diff」；AC-9 与「不含」第 ④ 条同步改成同一口径（产品面随动恰两处，测试面随动按清单）；AC-9 的旧名射程同时点名 `archi_api_check` / `archi_api_generate` 两个 **IPC 命令名**不属射程。
> **来源**: 本 change 目录 `explore.md` 全篇（§一 结论摘要 / §二 现状读数与载荷实测 / §四 三个目标与缺口 / §五–§十 五个工具的契约 / §十一 矩阵与提示词 / §十二 legacy 两步下线 / §十三 实现落点 / §十四 验收标准 / §十五 裁决记录）。架构盘点经 `archi_module` 取模型声明值（54 元素 / 48 带 `path`），锚点见「变更范围」。
> **性质**: **工具面重组轮**——不是加功能，是把 `archi_*` 从「一个工具一个主题」改成「一个问题一个工具」。工具名总数、`mount::registry()` 项数、矩阵名数、IPC 命令面全部不变；**两处经裁决的产品面随动**是 `ArchiDriftKind` 增第九值（`bindings` 恰追加一值）与 `Backend.Core.Archi` 接口定义扩容（生成物 `lib.i.rs` 重生成）——除此之外**产品面**零蔓延；**测试面随动**以 AC-12 的清单为限（规格已声明的机械随动，不属产品面蔓延）。
> **不含（范围收口，产品面出现清单外 diff 即误改；测试面随动以 AC-12 清单为限）**：
> ① **不改写面**——`archi_element` / `archi_relation` 的参数面、响应形状、保护闸、乐观锁逐字不变（只改其描述面里对已删工具的指路）；
> ② **不建内存图索引、不缓存、不出 Mermaid**——`resolve` / `trace` 每次现算，与 `archi_search` 同纪律；
> ③ **不动判据面**——`desktop-archi-api-check` 的 `apiFindings` 成因集、档位、`passed()` 三合取逐字不变；`apiWithoutPath` 只落 `modelWarnings[]`（`ArchiDriftKind` 新增一值，其档位映射恒 `warn` / `FixScope::Path`，既有值的档位与映射逐字不变）；
> ④ **不动 IPC 命令面与前端行为**——`archi_module` / `archi_drift` 两个 **IPC 命令名**不改（与 agent 工具名是两个独立字面量），九命令名与签名逐字不变、零新增 DTO 类型。**两处经裁决的产品面随动（其它产品面 / 命令面 / 绑定内容 diff 仍是误改）**：`ArchiDriftKind` 增第九值 `apiWithoutPath` ⇒ `Desktop.GeneratedBindings` 的 `bindings.ts` / `bindings.zod.ts` 各追加一值（经 `bindings:export` 重生成，MUST NOT 手编）；`Backend.Core.Archi` 的接口定义扩容至 **8 op / 36 `$defs`** ⇒ 生成物 `crates/core/archi/src/lib.i.rs` 重生成（经 `archi_contract(generate)`）。**测试面随动不属本项**——`src/lib/ipc.test.ts` 的九值断言与 `dto_test` / `*_test` / `drift/*_test` / `sdk/*_test` / `layout/mod_test.rs` / `lib_test.rs` / `phase_table_test.rs` 的随动以 AC-12 的清单为限（清单外零 diff）；
> ⑤ **不动模型拓扑**——本批零元素、零边、零 `path` / `entry` 改动；
> ⑥ **不做 `ref_missing` 超根盲区**（独立 explore 已裁定 withdrawn，见 explore §10.3 勘误）；
> ⑦ **不做 legacy Step 2**（删除 legacy 分支与 `### 实现文件` 表述）——本批只做 Step 1（模式判定改 `coverage` 事实）；
> ⑧ **不给 `composite` + `api = declared` 抬档**（恒 `warn`、不进 `passed`；本仓 6 个 `composite` 全无 `path` 且 `api` 缺省即 `declared` ⇒ 抬 `error` 会让 `passed = false` 恒定、`initialize` 的开相检查每次失败——这不是本批的选择题，见 R7）。

---

## 问题

### 一 · 三个真实目标，现有八件工具各自都够不着

| 目标 | 手上的东西 | 现有工具给不出的一步 |
|---|---|---|
| proposal 锁范围 + 资产缺口 | explore 的 5–8 个代码锚点 | 锚点文件「归谁管」：`archi_search` 只匹配名字 / summary / metadata / 资产路径，**不搜源码路径**；新文件在模型里没有可搜的名字；`archi_module` 只吃 FQN |
| 架构会话自主发散影响面 | 一个 FQN | 多跳（只有 1-hop）、最短路径（自己 BFS）、子树聚合（层级容器给空邻域）、边事实读数（`used` / 两桶只在 IPC） |
| 变更中「读模块 + 文件关联模块」 | 文件路径 | 一步反查模块：只能 `glob` 猜目录，或靠 `path` 前缀手算；`archi_file_tree` 的 `mark` / `owners` / `contains` 只有 IPC 面 |

### 二 · 层级容器邻域为空 —— 这是正确性缺口，不是效率问题

```
Backend.Core（9 个元素的 composite）
  ├─ 直接 dependsOn / dependedBy = 0     ← 现 archi_module 只给这个
  └─ 子树聚合：internal = 9 · incoming = 28 · outgoing = 0
```

用户问「改 Core 会影响谁」，现有工具返回空邻域。本仓 `composite` 共 6 个、`path` 全空——它们正是最需要用子树聚合回答影响面的元素。

### 三 · 薄概览的 `hasPath` 是错误判据，且是静默昂贵失败

一个布尔把三种语义压在一起：`composite` 空 `path`（**标准形态**）、`package` 空 `path`（合法但记警告）、`module` 空 `path`（必填违例）。本仓 6 个 composite 会被判成缺陷。

更贵的是误用形态：`archi_detail({file})` ⇒ 无 `element` ⇒ 返回 54 元素薄概览 **8900 B**，形状正常、零报错，模型极可能以为这就是「那个文件的模块信息」。删掉薄概览后同一调用直接 `Err` 指路。

### 四 · `check` 名实不符：默认不给原因

`archi_drift(scope = "summary")` 只给 12 个计数位；`message` 与 `occurrences` 在 `entries` 档才有，`suppressed[]` 全档拿不到。三个档位的存在理由从来不是「三种用途」，而是「怕返回太大」——**一旦承认「问题 + 位置 + 原因」必须给，分档就变成「默认不给原因」**，与 `check` 的语义对立。而本仓一次全仓判定的全量条目实测 **45.9 KB**（`apiFindings` 42,804 B + `modelWarnings` 3,127 B + `errors` 2 B，≈114 条），已占 50 KB 硬墙的九成——`cap_result` 一旦触发就按字节盲截断，**正好丢掉原因**。故「逐条给原因」只能按**预算内**口径成立（见 AC-5 / R3），这也是 B 方案的由来。

### 五 · 主题混装与重复

| 工具 | 混装 / 重复 |
|---|---|
| `archi_api` | 三动作跨四种性质：`check` 读、`bootstrap` 起草、`link` 算字符串、生成物写归 `archi_generate`；`link` 的真实使用量是 19 份 schema / 106 `$ref` / **跨元素引用 0** |
| `archi_scaffold` | 与 `archi_element` 参数面重复（草稿自己写着「写盘用 archi_element」），且 `archi_element.kind.description` 反向引用它（循环引用两处） |

`link` 移除无前置条件：合法引用（只允许直接子元素）永远用不到 `../`；非法引用在装载闸 ⑦ 就被逐字比对拒掉（且 ⑦ 的覆盖面严格大于判据面——`collect_refs` 递归收全文件）。

### 六 · 矩阵错配：消费 FQN 的工具没有坐标原语配对

九个格全都持有文件坐标（`design.md` 变更清单 / `tasks.md` 任务文件 / `git diff --stat`），而 `archi_module` 是纯 FQN 工具。`dev-design` / `code-review` 的判据（D10 每个变更文件恰在一个模块分组、C8/C9 diff ⊆ 变更清单）只能逐模块取 `path` 手算前缀。同时 `archi_api` 下发到 `implement` / `code-review` 两格，而它们只要 `check` 不要 `bootstrap`。

### 七 · 顺手缺口：`api = declared` + `path` 空是唯一完全无声的组合

`load_contracts` / `check` / `render` 三处都以 `path` 非空为前提 ⇒ schema 在盘但**不校验、不渲染、不进判据**；`noPath` 又豁免 `composite` ⇒ `composite` + `declared` + 空 `path` 零告警。**本仓实有 6 例**（6 个 `composite` 全无 `path`，而 `ApiStatus` 缺省即 `declared`，故省略 `api` 键等价于声明接口面），零回归——属「缝一下」，但恒定的 6 条也决定了它**只能恒 `warn`**（见 R7）。

---

## 提案

### 一 · 8 → 8：删 2、改名 3、新增 2

| 动作 | 现名 | 终名 | 一句话 |
|---|---|---|---|
| 新增 | — | `archi_resolve` | 坐标：文件 / 目录 / 集合 → 归属 · 区域 · 资产在盘 · 缺口 · 一跳 |
| 新增 | — | `archi_trace` | 拓扑：多跳邻域 · 最短路径 · 子树聚合 · 元素对边事实 |
| 改名 | `archi_module` | `archi_detail` | 纯 FQN；删薄概览；消除与 `ElementKind::module` 的词汇冲突 |
| 改名 | `archi_drift` | `archi_check` | 只给「问题 + 位置 + 原因」；吸收 `api.check` 的 `artifacts` |
| 改名 | `archi_generate` | `archi_contract` | 契约产物两阶段：`bootstrap` 起草 + `generate` 渲染写盘 |
| 移除 | `archi_scaffold` | — | 与写工具参数面重复，草稿不可落盘（知识零迁移） |
| 移除 | `archi_api` | — | `check` → `check.artifacts` / `bootstrap` → `contract` / `link` 删除 |
| 保留 | `archi_search` · `archi_element` · `archi_relation` | — | 发现 / 模型写（零改动） |

### 二 · 五层分工（工具描述体量按层受控）

```
坐标层  archi_resolve   零解析（路径前缀比较 + 在盘判定）        ≈2 KB
拓扑层  archi_trace     一次 load + 遍历，不读 schema / doc 正文
详情层  archi_detail    已知 FQN 的接口面与资产结构              ≈2.5 KB
判定层  archi_check     全仓扫描 + 问题投影（问题 + 位置 + 原因）
正文层  read / grep     文档整读；schema 片段按需
```

三者正交：`resolve` 轻、`detail` 重、`check` 稳（按范围裁剪）。

### 三 · 每个工具的一句话契约（细节归 specs）

- **`archi_resolve`**：入参 `files` / `dirs` / `elements`（至少一个，可组合）；出 `model` / `coverage` / `matches[]`（每文件归属，`element = null` 即无主）/ `elements[]`（三资产 `present` + `gaps` + 一跳邻居）/ `assetFiles`（资产落点）/ `gaps`（`unowned` / `paths` / `entries` / `docs` / `schemas` / `generated`）/ `region`（`dirs` 输入时的 `equal` / `inside` / `partial` / `containing` 四类）。**只出事实不出政策**，判据全部复用既有单点（`OwnerIndex::owner_of` / `module_roots` / `api::paths` / `range_covers`）。
- **`archi_trace`**：`action` 四值封闭。`expand`（`direction` + `depth` 1..3，节点带 `kind` / `summary` / `path`，边带 `apis` / `types`，`frontier` 给收敛点，`nodes ≤ 120` / `edges ≤ 240`）；`path`（最短链，找不到 `found: false` 而非 `Err`）；`subtree`（子树节点 + internal / incoming / outgoing 聚合）；`edge`（声明关系可空 + 代码使用 + 两桶 + 命中点 + `scannedFiles`，未声明的元素对也能查）。BFS 邻接按 FQN 排序 ⇒ 同输入逐字节相同。
- **`archi_detail`**：`element` 必填；省略即 `Err`，未知键（`file` / `files` / `dirs`）显式拒并指路 `archi_resolve`。保留 `modelFile` / `modelLine` / `assets` 三段 / `resolvedEntry` / `fileHash` / `api` 三路径 / `reading` / 坏模型诊断；描述收窄至 ≤1500 B；「元素不存在」末句改为「不知道 FQN 时用 `archi_search` 检索」。
- **`archi_check`**：删除 `scope`，改范围圈定 `elements` / `files`（不传 = 恒全仓；传了 = 判定后过滤，`passed` 仍按全量判）。响应删 `counts` / `model` / `modelHash` / `durationMs`，改为「每条都带 `message` + `occurrences`」的 items + `suppressed[]`（含 `via` / `reason`）+ `artifacts` 三类差异。**B 方案**：`error` 档恒全量；`warn` 档超 24 KB 预算时按 `kind` 聚合为 `{ kind, count, message, hint }`（**聚合条目仍带 `message`**）并置 `truncated` + 分槽计数留痕。**「逐条含 `message`」的射程是预算内的条目**——本仓全量载荷实测 ≈45.9 KB，24 KB 内给全 114 条不可能，抬预算到撞 `MAX_RESULT_BYTES` 只会让 `cap_result` 盲截断丢原因。
- **`archi_contract`**：`action` 二值。`bootstrap`（按 FQN 出 schema 骨架 + doc 骨架，零写盘，形态归 `desktop-archi-api`）；`generate`（渲染 → 逐份保护 → 端口写盘，三字段响应不变）。`ToolTier::Write`（`bootstrap` 随降为写面——起草与落盘不被档位切开）。`remedy` 政策位消失（读 `artifacts` 与写 `generate` 同工具，工具自己知道能不能写）。

### 四 · 矩阵与两条不变量

| `(phase, role)` | 下发（序即向量序） | 名数 |
|---|---|---|
| `proposal` / executor | detail · search · resolve · check · element · relation | 6 |
| `dev-design` / executor | detail · search · resolve · trace · check · contract · element · relation | 8 |
| `dev-design` / evaluator | detail · search · resolve | 3 |
| `code-analyze` / executor | 同 dev-design | 8 |
| `code-analyze` / evaluator | detail · search · resolve | 3 |
| `test-design` / executor | search · detail · resolve | 3 |
| `implement` / executor | detail · resolve · check | 3 |
| `code-review` / evaluator | detail · resolve | 2 |
| `acceptance` / evaluator | detail · resolve | 2 |
| archi 来源臂 | 全 8 名 | 8 |

- **`detail ⇒ resolve`**：凡下发 `archi_detail` 的格与臂，SHALL 同时下发 `archi_resolve`（消费 FQN 的工具必须与坐标原语配对）。
- **`trace` 不跟铺**：只在「分析本身就是职责」的相位（两处登记相位的 executor + archi 臂）——evaluator 做多跳影响分析即评估范围蔓延（C8/CA2 判据是「diff ⊆ 清单」，不是「影响面多大」）。
- **写权对拍集不变**：`{archi_element, archi_relation}` ⟺ `model_write_lock == None`；`archi_contract` 与 `archi_check` 不参与该对拍。
- **计数不变**：工具名 8、`mount::registry()` 19、archi 臂 15、`dev-design/executor` 总名数 17。

### 五 · 提示词与知识

`archi-knowledge.md` 的工具面改为「全相位读四件（`archi_search` / `archi_detail` / `archi_resolve` / `archi_check`）+ 两格例外（`archi_trace` / `archi_contract`）+ 写两件」，探索顺序写成：**文件/目录 → `resolve`；已知模块 → `detail`；追依赖/影响 → `trace`；哪里违反判据 → `check`；契约产物 → `contract`**。`src/prompts/` 下 **8 份**角色 md 按新矩阵改工具行（含两名 evaluator 的 `archi_module` → `archi_detail` + 加 `archi_resolve`；其余 6 份零涉及）；`proposal-planner` 的架构盘点改「先 `archi_resolve(files = 锚点)` 取切片」，模式判定改 `coverage` 事实（legacy Step 1）。

---

## 能力

### 新增的能力

无——本批不新建能力目录（`openspec/specs/` 下无新目录）：工具面重排全部落在既有能力的增量内，五份被改能力见下。

### 修改的能力

| 能力 | 分类 | 增量摘要 |
|---|---|---|
| `desktop-archi-agent` | **修改** | 新增 `archi_resolve` / `archi_trace` 两条 requirement；`archi_module` → `archi_detail`、`archi_drift` → `archi_check`、`archi_generate` → `archi_contract` 三条改名并重写响应形状；删 `archi_api` / `archi_scaffold` 两条（附 Reason / Migration）；矩阵、档位、知识、写工具描述面随动；`archi_contract` 改名不引入目录派生别名的约束（`Backend.Core.Foundation` 的转发别名扫描窄化为测试面随动） |
| `desktop-archi-drift` | **修改** | 新增「无 `path` 的声明接口面诊断（`apiWithoutPath`）」——`modelWarnings[]` 加一类，与 `noPath` 并列，恒 warn、不进 `passed`；词汇面 `ArchiDriftKind` **八值 → 九值**（新值末位）、`drift_fix_scope` **八行 → 九行**（`apiWithoutPath` → `FixScope::Path`）、`FixScope` 仍九值、报告 `version` 仍 `4`；由此 `bindings` 恰追加一值（`Desktop.GeneratedBindings`） |
| `desktop-archi-model` | **修改** | 消费面词汇对拍的「`archi_module` 工具响应」面改指 `archi_detail`；`ELEMENT_FIELD_NAMES` 的消费侧由已删的 `archi_scaffold` 草稿改指写工具参数面；IPC 命令面场景里指向 agent 薄概览的一句改指 `archi_search`；绑定面口径改为「命令清单仍九条、零新增 DTO 类型；唯一 diff 是 `ArchiDriftKind` 第九值」 |
| `desktop-agent-execution` | **修改** | `SessionInjections.tools` 名字清单、archi 臂清单、`mint_archi_context` 铸造判据名清单、tier 档位句随 8 名新面更新（计数不变） |
| `desktop-phase-prompts` | **修改** | 角色 md 的 archi 工具可提及面表按新矩阵重列；`proposal-planner` 的架构盘点与模式判定换面；`implementation-generator` / `code-review-evaluator` / `dev-design-evaluator` / `code-analyze-evaluator` 的工具行（8 份 md 改 / 6 份零涉及，见「变更范围」） |

**零涉及（本批不产这些能力的 spec delta）**：`desktop-archi-api`（`bootstrap` 双草稿形态不变）、`desktop-archi-api-check`（判据面零改动）、`desktop-archi-canvas` / `desktop-archi-file-tree` / `desktop-archi-contract-panel` / `desktop-archi-chat`（IPC 与前端零变化）、`desktop-write-protection`（写权锁面不变）、`desktop-ipc-type-bindings`（绑定**机制**与命令清单零变——只有生成物内容随 `ArchiDriftKind` 一值变化，该随动登记在 `desktop-archi-drift`）。

---

## 变更范围

### 涉及模块

| 模块 FQN | 处理 | 预期 path（模型声明值） | graph | doc | api |
|---|---|---|---|---|---|
| `Backend.Core.Archi` | 改：新增 `resolve.rs` / `trace.rs`（落在既有 `path` 内，**不新建元素**）；`owner.rs` 增 `OwnerMatch`；`dto.rs` 删 `module_overview` + 改「元素不存在」末句 + 收口 `ElementKind::requires_path()` / `allows_multiple_paths()`；`relation.rs` 抽 `pair_facts`；`api::paths` 放开 `range_covers`；`drift/mod.rs` 加 `apiWithoutPath`；`api/` 下仅清 `archi_api` / `link` 的文档注记与 `SCHEMA_WRITER_NOTICE` 自查句（判据面零改动）；**测试面随动**：`dto_test` / `*_test`（含 `api/schema_test.rs` 的旧名注记、`tests/vocabulary_test.rs` 的 `ArchiDriftKind` 九值断言）、`drift/*_test` 与 `tests/corpus/drift/expected/*.json` 金样（`apiWithoutPath`）、`lib_test.rs` | `./packages/desktop/src-tauri/crates/core/archi/` | 沿用：零新元素、零新边（`resolve` / `trace` 与既有依赖同向）；生成物 `lib.i.rs` 同批重生成 | 无：既有 `Archi.md` 不在本相位更新，`resolve` / `trace` 的理由落 design 相位文档增量 | 受影响：**响应类型由契约拥有**——接口定义由 2 op / `$defs {}` 扩为 **8 op / 36 `$defs`**（`resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` + `Resolve*` / `Trace*` / `PairFacts` / `ArchiDriftKind`），生成器产 `pub struct` / `pub enum`、手写侧只填值；**仍不进 IPC 命令签名、不进 `bindings`**；既有 `doc` 操作面不变 |
| `Backend.Core.Foundation` | 改（**测试面随动**）：`src/layout/mod_test.rs` 的「全包零 `archi_contract` 符号」反向扫描窄化为目录派生两项（`archi_contract_dir` / `archi_contract_rel_dir`）——新增的 agent 工具名 `archi_contract` 与旧粗判据互斥，断言意图（契约目录复用 `archi_models_dir`、MUST NOT 新造别名）逐字保留；产品面零字节改动、零新增派生函数 | `./packages/desktop/src-tauri/crates/core/foundation/` | 沿用 | 无 | 无：`Foundation.schema.json` 的 9 op 与契约资产零改动 |
| `Desktop.GeneratedBindings` | 改：`bindings.ts` / `bindings.zod.ts` 的 `ArchiDriftKind` 末位追加 `apiWithoutPath`（**生成物，经 `bindings:export`；MUST NOT 手编**） | `./packages/desktop/src/types/generated/` | 沿用 | 无（`api = none` 元素，无契约资产） | 无：生成物是 IPC 出线类型的投影，不是本批的接口面 |
| `Backend.Infra.AgentRuntime` | 改：`sdk/mount.rs`（改名 3 + 新增 2 + 删 1，registry 仍 19）、`sdk/archi_tool.rs`（payload 重排）、`sdk/archi_drift_view.rs`（三 scope 合一 + tier 分槽 + 预算裁剪）、`sdk/tools.rs` / `sdk/runner.rs` / `compose.rs`（名清单与矩阵）、`archi-knowledge.md`；**测试面随动**：`sdk/*_test.rs`（含 `compose_test.rs` / `archi_knowledge_test.rs`） | `./packages/desktop/src-tauri/crates/infra/agent/` | 沿用：仅既有边上的 `types` 名字面量随新面刷新（`from` → `to` 方向不变） | 无 | 受影响：8 个 agent 工具的名字 / 参数面 / 响应形状（**不出 IPC**）；`archi_check` 的条目词汇随 `ArchiDriftKind` 增第九值（bindings 随动归 `Desktop.GeneratedBindings`，见「不含」④） |
| `Backend.Core.Workflow` | 改：`src/prompts/` 下 **8 份**角色 md 的工具行与架构盘点——`proposal-planner` / `dev-design-planner` / `code-analyze-planner` / `test-design-planner` / `implementation-generator` / `code-review-evaluator` / `dev-design-evaluator` / `code-analyze-evaluator`（两名 evaluator 只做 `archi_module` → `archi_detail` 与加 `archi_resolve`；8 份为旧名 grep 实测命中面）；其余 6 份零涉及；**测试面随动**：`src/write/phase_table_test.rs` 的 `ARCHI_PROMPT_MATRIX`（8 份 md × 八维）随工具行换面（同文件的 Check List ID 序守卫零改动） | `./packages/desktop/src-tauri/crates/core/workflow/` | 沿用 | 无 | 无：prompt 是文本资产，无接口面 |

**关系变更**：无（`from` → `to` 集合逐条沿用；`Backend.Infra.AgentRuntime` → `Backend.Core.Archi` 的 `types` 名字面量随 `resolve` / `trace` 新增类型刷新，方向与理由不变）。

**未归属锚点 / 待定拓扑**：无——全部 explore 锚点都落在上述模块的 `path` 内；`Desktop.GeneratedBindings` 与 `Desktop` 的 `src/lib/ipc.test.ts` 是 `ArchiDriftKind` 九值的机械随动，`Backend.Core.Foundation` 的 `src/layout/mod_test.rs` 是 `archi_contract` 改名的机械随动（工具名与「零转发别名」粗判据互斥），`Backend.Infra.ArchiRuntime` 的 `crates/infra/archi/src/lib_test.rs` 九值断言是同一随动（窄例外登记在「禁止修改模块」），四者均已映射到元素；测试面随动的完整清单见 AC-12。

### 禁止修改模块

| 模块 FQN | 原因 |
|---|---|
| `Backend.Shell` | IPC 命令面零变化：`archi_module` / `archi_drift` 是**命令名**，与 agent 工具名是两个独立字面量；本批零新命令、零 DTO 形状变更 |
| `Backend.Infra.ArchiRuntime` | 生成物写盘单点（`write_artifacts`）与报告落盘零变化：`archi_contract` 只是把端口调用挂到工具面。**窄例外一行**：`crates/infra/archi/src/lib_test.rs` 的 `ArchiDriftKind::ALL` 长度断言（8 → 9）随九值随动——禁令理由指向产品面的写盘端口与报告落盘，测试断言不在其射程内；模块产品面零字节改动 |
| `Desktop` | 前端零**行为**改动：无新 IPC、无 DTO 字段。**窄例外一行**：`src/lib/ipc.test.ts` 的 `ARCHI_DRIFT_KINDS` 数组与两处「八值 / 九值」断言随九值随动（该文件在 AC-12 的测试面清单内）。生成物 `bindings.ts` / `bindings.zod.ts` 属 `Desktop.GeneratedBindings`（已列于涉及模块），不构成本禁令的例外 |

---

## 验收标准

1. **AC-1（锁范围）**：含 5 个锚点的 change，一次 `archi_resolve(files = anchors)` 返回归属（含无主）、三资产在盘、缺口分类、资产落点与一跳邻居；`proposal.md` 的 `### 涉及模块` 能逐项引用，无需逐元素 `detail`，且不再靠「薄概览有无 `path`」判 legacy。
2. **AC-2（影响面）**：`archi_trace(expand, direction = in, depth = 2)` 一次给出 2 跳入向子图 + `frontier`；`archi_trace(subtree, "Backend.Core")` 给出 9 internal / 28 incoming / 0 outgoing 聚合读数；全程不读模型 TOML、不逐邻居调 `detail`。
3. **AC-3（文件 → 模块）**：`archi_resolve(files = [.../archi_tool.rs]).matches[].element` 一步给出 `Backend.Infra.AgentRuntime`；无归属集合 = `matches[]` 中 `element = null` 的条目（源码文件，与 `gaps.unowned` 同集），`design.md` 的模块分组与 `matches[]` 的归属读数一致。
4. **AC-4（区域查询）**：`dirs = [.../crates/core]` ⇒ `inside` 8 个、`containing` 1 个（`Backend`）；`dirs = [.../desktop/src/components]` ⇒ `inside` 15 个、`partial` 1 个（`Desktop.Shell`，`insidePaths` 2 / `outsidePaths` 3）、`containing` 1 个（`Desktop`），与手工核对逐项一致。
5. **AC-5（给原因，预算内逐条）**：`archi_check()` 无参时响应内零 `counts` / `model` / `modelHash` / `durationMs`，`suppressed[]` 每条含 `via` + `reason`；**预算内**（`CHECK_BUDGET_BYTES = 24 KB`）`errors[]` / `apiErrors[]` / `warnings[]` / `apiWarnings[]` / `modelWarnings[]` **逐条含 `message`**（本仓全量载荷实测 ≈45.9 KB、114 条，物理上装不进 24 KB，故「逐条」的射程是预算内的条目）；**超出预算**时 `error` 档（`errors` / `apiErrors`）**恒全量、一条不丢**，`warn` 档（`warnings` / `apiWarnings`）按 `kind` 聚合为 `{ kind, count, message, hint }`——**聚合条目仍带 `message`**——并置 `truncated = true` + 分槽计数留痕。MUST NOT 以「逐条」为由抬预算撞 `MAX_RESULT_BYTES`（`cap_result` 盲截断会让 JSON 不可解析，正好丢掉原因）。
6. **AC-6（范围）**：`archi_check(elements = ["Backend.Core.Checks"])` 只返回该元素相关条目，`files` 同理；过滤后 `passed` 仍按全量判定。
7. **AC-7（预算裁剪）**：构造超预算场景，`apiErrors` 恒全量、`apiWarnings` 按 `kind` 聚合且每条聚合项**带 `message`** 与指路句，响应置 `truncated = true` 并留分槽计数；`passed = false` 时 error 档条目一条不丢。
8. **AC-8（契约两阶段）**：`archi_contract(bootstrap, element)` 出双草稿且零写盘；`archi_contract(generate)` 渲染 + 写盘；`bootstrap` 在 `default` 档被拒（写面）。
9. **AC-9（改名与移除）**：作为 **agent 工具名**，`archi_scaffold` / `archi_api` 在 registry / 矩阵 / 提示词 / 知识 / 产品源码内零命中——射程三条：① `archi_api_check` / `archi_api_generate` 是 **IPC 命令名**（命令面字面量），不属射程；② 负向断言里的旧名字面量（守卫的判据对象）不属射程；③ 规格的 REMOVED 留痕与迁移说明不属射程。**两处断言级豁免、本批零改动**：`crates/core/foundation/src/layout/mod_test.rs` 的负向断言 `!source.contains("archi_api")` 与 `crates/core/agent/src/runner_test.rs` 的注入面夹具名 `archi_module`；**同文件的第三处是随动不是豁免**：`layout/mod_test.rs` 的「全包零 `archi_contract` 符号」扫描窄化为 `archi_contract_dir` / `archi_contract_rel_dir` 两项（`archi_contract` 现是工具名，旧粗判据与改名互斥；断言意图逐字保留、产品面零改动）。**本条只登记旧名的豁免 / 随动点、不穷举测试面**——其余测试面随动（含同文件的第三处）由 AC-12 的清单统辖，两处豁免点本身零 diff；`archi_detail()` 无参 → `Err`；`archi_detail({file})` → `Err` 指路；`archi_detail` 定义 ≤1500 B。
10. **AC-10（不变量）**：遍历全部 `(phase, role)`，「下发 `detail`」⟹「下发 `resolve`」成立且有断言。
11. **AC-11（`apiWithoutPath`）**：`api = declared` + `path` 为空的 `composite` 出 `modelWarnings[]` 条目（`kind = apiWithoutPath`，`message` 点名元素 FQN 与 `kind`、「接口面不在判据射程」、「schema 在盘但从未被读取」）；**判据只有这两条**（schema 是否在盘不作门槛，构造用例取「schema 在盘」一例即可）；`passed` 不受影响；同组合的 `module` 同时有 `noPath` 与 `apiWithoutPath` 两条。**恒 warn 不可抬档**：本仓 6 个 `composite` 全部无 `path` 且 `api` 缺省即 `declared` ⇒ 每次全仓判定恒产出 6 条，抬 `error` 会让 `passed = false` 恒定、`initialize` 相位的 `ArchiCheck`（`on_fail = Terminal`）在每个 change 开相失败。
12. **AC-12（零蔓延 + 两处经裁决的产品面随动）**：工具总数 8、registry 19、archi 臂 15、`dev-design/executor` 17 逐项不变；零 IPC 命令、零新增 DTO 类型、`config.schema.json` 零变更。**产品面随动恰两处**：`bindings` 的 `ArchiDriftKind` 末位追加 `apiWithoutPath`（`bindings.ts` / `bindings.zod.ts` 经 `bindings:export` 重生成，MUST NOT 手编）与 `crates/core/archi/src/lib.i.rs` 重生成（`Backend.Core.Archi` 接口定义 8 op / 36 `$defs` 的渲染结果）。**测试面 diff 限于「变更范围」两表已声明的随动**：`dto_test/*_test`（含 `api/schema_test.rs`、`tests/vocabulary_test.rs`）、`drift/*_test`（含 `tests/corpus/drift/expected/*.json` 金样）、`sdk/*_test`（含 `compose_test.rs` / `archi_knowledge_test.rs`）、`ipc.test.ts`、`layout/mod_test.rs`、`lib_test.rs`（`core/archi` 与 `infra/archi` 各一处）、`write/phase_table_test.rs`（`ARCHI_PROMPT_MATRIX`）；**清单外零 diff**；`packages/desktop/package.json` patch +1。

---

## 风险

| # | 风险 | 处置 |
|---|---|---|
| R1 | **改名传播面**：8 个工具名散落在 2 个 crate、8 份 prompt（`proposal-planner` / `dev-design-planner` / `code-analyze-planner` / `test-design-planner` / `implementation-generator` / `code-review-evaluator` / `dev-design-evaluator` / `code-analyze-evaluator`）、5 份 spec、多个测试文件；漏一处即「名不副实的旧面残留」。另一类**反向碰撞**：`archi_contract` 与 `foundation` 侧「全包零 `archi_contract` 符号」的转发别名扫描同名，粗判据会把新工具名当成别名 | AC-9 用「旧名零命中」做机械守卫；`mount.rs` 常量改名后由编译器兜住跨 crate 引用；spec 侧逐条 RENAMED / MODIFIED；反向碰撞按 AC-9 第三处处置——把该扫描的判据收窄到目录派生两项（`archi_contract_dir` / `archi_contract_rel_dir`），断言意图逐字保留、产品面零改动 |
| R2 | **混名期**：`archi_module` / `archi_drift` 作为 **IPC 命令名**保留，与 agent 工具名 `archi_detail` / `archi_check` 不同名 | 在 `desktop-archi-model` 与知识文本里明写「IPC 命令面与 agent 工具面是两个字面量」；本批零 IPC diff 即证据 |
| R3 | **`check` 载荷预算**：全量 items（含 `message` + `occurrences`）在本仓实测 **45.9 KB**（`apiFindings` 42,804 B + `modelWarnings` 3,127 B + `errors` 2 B，全 warn 档 ≈114 条），**24 KB 内给全每条 `message` 在数学上不可能**；抬预算到 48 KB 也只剩约 2 KB 余量，而 `cap_result` 的硬顶 50 000 B 一旦触发即按字节截断、JSON 不再可解析（正好丢掉原因，最坏的失败模式） | 24 KB 阈值的 B 方案（error 档恒全量、warn 档按 `kind` 聚合为 `{kind, count, message, hint}` + 指路句 + `truncated`），AC-5 / AC-7 按**预算内逐条**口径验；档位分段在投影层做（`tier` 保持 `#[serde(skip)]`，不新增 DTO 字段） |
| R4 | **`bootstrap` 降为 Write**：`default` 档下不可用，两处登记相位的 `bypassPermissions` / `acceptEdits` 语义未变但可用面收窄 | 自洽判断已在 explore §9.3 记档：起草与落盘不该被档位切开；两处相位在 `default` 档下本来也无法 `write` 落盘 |
| R5 | **`trace` 的评估范围蔓延**：evaluator 拿多跳影响分析会偏离「diff ⊆ 清单」判据 | 矩阵只给两处登记相位的 executor 与 archi 臂；`code-review` / `acceptance` 零 `trace`（AC-10 之外另有一条矩阵断言） |
| R6 | **`resolve` / `trace` 的进出面**：本批选定「响应类型由契约拥有」——它们进 `Backend.Core.Archi` 的接口定义与生成物 `lib.i.rs`（生成类型自带 `specta::Type` 派生），但**不进 IPC 命令签名、不进 `bindings` 注册集**；易被误读成「既然进契约就顺手加个 IPC 命令 / 顺手把类型塞进绑定」 | spec 明写「零 IPC 命令 / 不进 `bindings` 注册集」，AC-12 同时守「bindings 恰 `ArchiDriftKind` 一值」与「生成物恰 `lib.i.rs` 一份」 |
| R7 | **`apiWithoutPath` 恒 warn 不可抬档**：本仓 6 个 `composite`（`Backend.Core` / `Backend.Infra` / `Backend.Tools` / `Desktop.Views` / `Desktop.Components` / `Desktop.Components.Standard`）全部无 `path`，而 `ApiStatus` 缺省即 `declared` ⇒ 该条目在**每一次**全仓判定里恒产出 6 条 | 恒 `warn`、不进 `passed`：抬 `error` 会让 `passed = false` 恒定，`initialize` 相位的 `ArchiCheck`（`on_fail = Terminal`）在**每一个** change 开相失败；要抬档须先给 6 个 composite 补 `path` 或改 `api = none`（拓扑变更，独立 change）——本批 MUST NOT 留「未来可考虑抬档」的口子。验证用构造用例（`composite` / `module` 各一），AC-11 只断构造形态 |
| R8 | **legacy 过渡期双轨**：Step 1 只换模式判据，`### 实现文件` / 测试文件表述仍在 | Step 2（删 legacy 分支与相应 requirement）记入独立 change；本批的 `proposal-planner` 仍写双模式，但模块模式判定改 `coverage` 事实 |
| R9 | **三处「少一层 `../` 会绕过」旧论断**：与 `ref_missing` 勘误同址，若与 `ref-missing-prefix-blindspot` 并行改动会在 `drift/mod.rs` 附近相遇 | D 项由该 change 收编，**文件不重叠**（本批只动 `drift/mod.rs` 的 `model_warnings` 构造段，不动 `api/` 判据面）；两者可并行，但合并顺序上本批先合以免 `modelWarnings[]` 槽位重写冲突 |
| R10 | **`region` 的语义与 `OwnerIndex::owner_of` 方向相反**：目录查询若误用最长前缀匹配，会只返回最内层包含者（查 `crates/core` 得到 `Backend`，8 个 `Backend.Core.*` 全丢） | `region` 与 `matches` 在契约上分成两个键（explore §5.4 的实测表即验收基线，AC-4 逐项核对） |
| R11 | **既有资产缺口不在本批补齐**：`Backend.Infra.AgentRuntime` 无模块文档、无接口定义，本批只改工具面与行为，MUST NOT 顺手补写其模块文档或接口定义（`archi_check` 会继续报 `docMissing` / `schemaMissing`，皆 warn 档）。**唯一例外是本批自己的行为变化必须兑现的契约**：`Backend.Core.Archi` 的接口定义扩容（8 op / 36 `$defs`）与其生成物 `lib.i.rs` 重生成——新增导出面没有契约声明即 `apiMissing`（`error` 档），属本批必须兑现的部分；**契约先行期红灯是正常态**（手写同名定义与生成类型撞 `E0255`），由实现相位同批追上，MUST NOT 用删契约 / 放宽判据 / `api = none` 消红 | 变更范围表的 doc / api 列逐格写「无 / 受影响」；其余元素零契约改动 |

> **复核对账（合并 master 0.7.72 后）**：master 先行合入了消费侧依赖种类与严格对账（`ArchiDriftKind` 的 `globImport`、`edge_used_for` + `api_buckets_by_kind`、`scan` 的 `type_names` / `name_blind` / `reexport`）以及 dev-design 停挂 `ArchiCheck`。本变更与之合流后，上文所有「`ArchiDriftKind` 八值 → 九值 / 第九值」的表述读作「九值 → **十值**」（`apiWithoutPath` 与 `globImport`），`drift_fix_scope` 为**十行**，`FixScope` 仍九值、报告 `version` 仍 `4`。**经裁决新增的产品面随动一项**：`PairFacts` / `EdgeReport` 增 `nameBlind`（名字不可枚举时 `declaredNotUsed` 不可判、留空），二者是工具线面、零 `bindings` 键。`archi_scaffold` 退役后，master 的关系种类知识文本改落 `mount.rs` 四处 `description` 与 `archi-knowledge.md`。详见 `tasks.md` 末节。
