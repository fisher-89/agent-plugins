# 0001 · 架构模型的粒度与取数口径

> 记录基线模型（`.dev-team/architecture/models/`：每元素一份 `<FQN 段链去叶段>/<叶段>.toml`，与 `<叶段>.md` 同目录伴生）的判据：为什么这些元素存在、为什么这些边存在、什么一律不写进模型。
> 取数口径固定为两类机械事实：**`Cargo.toml` 的 `[dependencies]` 声明**（后端）与 **`import` 语句**（前端）。
> 判据之外的元素与边一律不写——「觉得应该连一条」不是判据。
>
> **本记录只持判据与决策，不持读数。** 元素数 / 关系数 / 逐文件分布 / 判据条数一律由 `archi_graph` / `archi_drift` 现算，`modelHash` 是唯一版本锚——手抄的读数一定会漂，且错了没有判据会发现它。需要「当下是多少」时跑一次工具，不要读本文件。

## 1. 结论

模型的每个元素都能归属到一条覆盖判据（crate / 视图 / 视图内子域 / 共享组件 / 原语层 / 生成物中继 / 壳 / 容器），每条关系都能指到一处具体声明（`Cargo.toml` 段落或 `import` 行）。后端边全部来自 `[dependencies]` 段、前端边全部来自 `import` 证据；模型按元素分文件（`models/<FQN 段链去叶段>/<叶段>.toml`，与 `<叶段>.md` 同目录伴生），每条 `[[relation]]` 声明在其 `from` 元素自己的文件里。孰多孰少是登记簿事实，由工具给出。任一诊断（成环 / 依赖祖先 / 未定义引用 / 孤儿层级 / 错位元素 / 错位关系）非零即整图停摆，故本记录同时也是「哪些写法会立刻停摆」的清单。

## 2. 粒度判据与元素类型

| 档 | 判据 | 反例（什么不进模型） |
|---|---|---|
| 后端到 crate | `crates/{core,infra,tools}/<dir>/` 每个成员 crate 一元素（裸名 CamelCase），壳 `Backend.Shell` 覆盖 `src-tauri/src/` | crate 内部的 `parse` / `graph` / `dto` / `runner` 等模块文件一律不建元素——内部模块划分不是架构声明，且随重构高频漂移；它们只出现在对应 crate 的 `summary` 里，如 `Backend.Core.Archi` |
| 前端到视图 | `views/<view>/` 每目录一元素、`views/welcome-view.tsx` 单文件一元素；视图内子域 = 除 `components` / `hooks` 外、**递归**非测试源文件 ≥ 3 的子目录 | `views/changes/components/`（2 文件）不构成子域，不建元素；视图内的 `hooks/` / `lib/` 不建元素（其 import 仍计入所属视图） |
| 前端到组件 | `components/agent/*.{ts,tsx}` 与 `components/standard/*.tsx` 每文件一元素（排除测试与 barrel `index.tsx`）；`components/ui/` **收敛为 1 元素** | `components/ui/` 不逐文件建元素：原语层恒被依赖、不承担「谁能依赖谁」的判定，逐文件建元素只增噪声；`Desktop.Components.Ui` 一个元素承载整层 |

子域计数的分母按**递归口径**含其 `hooks/` 下的文件（不是只数直属文件）；本仓达标者为 `Flow` / `Renderers` / `Agent` 三处——具体文件数随代码演进，由文件枚举现算。

元素类型与粒度档对应：crate（`crates/{core,infra,tools}/<dir>/`）与两个包根（`Backend` / `Desktop`）`kind = "package"`（`path` 至多一条包根：持根路径即兜底面，纯容器可留空）；**六个容器全 `kind = "composite"`**（`Backend.Core` / `Backend.Infra` / `Backend.Tools` / `Desktop.Views` / `Desktop.Components` / `Desktop.Components.Standard`——纯分组、无层级、空 `path` 正是标准形态；`domain` 已退役）；目录 / 视图 / 单文件组件（含 barrel 与生成物中继）`kind = "module"`（`path` 必填、可多条 = 若干根的清单）。`composite` 不承担层级，只把过多的同级元素分类、可嵌套在任意类型之上；`path` 选填，填了即持文件并可作端点，不填则纯分组。`path` 是**覆盖范围**、不承载入口推导；入口只由 `entry` 三态给出。

## 3. 容器 `path` 选填；包根兜底文件归属；barrel 是目录模块的入口

包含关系由 FQN 前缀表达，不由关系表达。六个容器**全 `composite`**（`Backend.Core` / `Backend.Infra` / `Backend.Tools` / `Desktop.Views` / `Desktop.Components` / `Desktop.Components.Standard`）：无层级、不持文件，空 `path` 就是它的形态本身。六个容器的 `path` 都是**选填**字段，本基线全部留空；填了即「它自己持有文件」，该元素因而可以成为关系端点（容器持 `path` 只在「该范围内没有任何应被单独建模的东西」时成立）。容器持 `path` 时须留意：子元素依赖它会写出「子 → 父」，`dependsOnAncestor` 立即停摆——本基线因此让六个容器保持空。

两个包根 `Backend` / `Desktop` 不在此列：它们是 `kind = "package"` 的**持有者**，各持根路径（`./packages/desktop/src-tauri/` 与 `./packages/desktop/src/`），把未被更具体元素认领的文件兜在自己名下。这是「包 = 文件归属兜底面」的显式表达；`Backend` 与 `Desktop` 因而可以成为关系端点（如 `Desktop → Desktop.GeneratedBindings`），不属于「容器随手连边」。

barrel 不是容器的特权，而是**目录模块**（`kind = "module"` 的叶）的入口：每个目录形态的视图 / 视图内子域 / `components/ui` 各持一个 `index.ts`，`Desktop.Components.Agent` 亦为目录型 `module`（`path` = `./packages/desktop/src/components/agent/`）——约定默认候选已退役，入口须显式声明；未声明者计入入口债，名单由 `archi_drift` 给出。生成物中继 `Desktop.GeneratedBindings` 是**明说无入口**的叶元素（三个生成文件是叶子集合、没有 `index.ts`，见第 7 节），写法是 `entry = "none"`：MUST NOT 为它造入口，MUST NOT 用「省略 `entry`」冒充。目录模块因此合法成为关系端点，且端点边是**集合**而非条数：`Desktop.Components.Agent` 的**出边** = 入口 `index.tsx` 重导出的直属文件 ∪ 目录内直属文件 import 的其它元素；**入边** = 所有 import `@/components/agent` 的已声明元素。其余目录入口只 re-export 本元素直属文件，`from == to` 的自边被 `scan` 丢弃 ⇒ 前端关系数不因入口而变。

两条反例分别是：

- **禁的是「子 → 父」前缀边**：把 `components/standard/hooks/` 归给容器 `Desktop.Components.Standard`，就会写出 `Standard.Dailog → Standard` 这类「子依赖父」，`dependsOnAncestor` 立即停摆；故 hooks 目录不入模型。
- **barrel 自持文件不是前缀边**：`Desktop.Components.Agent → Desktop.Components.Agent.AgentInput` 是「父 import 子」（装配依赖），方向合法，与包含无关。

## 4. dev 边排除

后端关系只取 `[dependencies]` 段内指向 workspace 内包的声明（`{ workspace = true }` 与 `{ path = … }` 同权），`[dev-dependencies]` 与 `[build-dependencies]` 按**段落整体**排除，而不是「挑几个明显成环的排除」。实测 4 条 dev 边：`workflow → orchestration`、`orchestration → store`、`workflow → store`、`checks-runtime → workflow`。前三者与生产边 `orchestration → workflow`、`store → workflow` 合起来即 `cycle`；只按「`workflow ⇄ orchestration`」一条举例排除，仍会漏掉 `workflow → store` 并让整张图停摆。

test-only 互依的事实由 `Cargo.toml` 自身承载，模型 MUST NOT 重复表达；排除 dev 段落不改变任何生产边。

## 5. 反向边在案：`Backend.Tools.ExportBindings`

`Backend.Tools.ExportBindings → Backend.Shell`（`path = "../../../"`）是模型内唯一「工具依赖壳」的倒置边，不是笔误：导出命令面 bindings 必须以壳的包为依赖。同理，壳的出边集、以及 `Backend.Infra.Watch` / `Backend.Core.Agent` 的出边为零，都是 `Cargo.toml` 的直读结果，不是取舍。

## 6. 元素无 `gate` 字段

`gate`（`off` / `warn` / `strict`）已于 0.7.86 下线：定级恒由判据类别 × 元素事实派生，档位字段零消费方。模型与投影 DTO 不再含该字段。

## 7. 封闭排除面

以下位置不建独立元素：`src/hooks/**`、`src/lib/**`、`src/types/**`（`types/generated/` 已由生成物中继元素归属）、`src/components/standard/hooks/**`；`*.test.{ts,tsx}` 与 `src/test-setup.ts` 不参与扫描。

- 顶层 `hooks` / `lib` 与 `types/` 的其余文件归属落到包根 `Desktop`（最长前缀兜底），其 import 计入 `Desktop` 的端点——这是 `Desktop → Desktop.GeneratedBindings` / `Desktop → Desktop.Components.Ui` 两条关系的来源；
- `components/standard/hooks` 不入模型是为了避免把 hooks 归给容器（本基线容器不持 `path`；若归给容器再让子元素依赖它，就会写出「子 → 父」边）；
- **粒度 ≠ 解析面**：视图目录内的 `hooks/` / `lib/` 文件不建元素，但其 `import` 计入所属视图元素——否则「指向 `Desktop.GeneratedBindings` 的命令面边」无法全部成立（其中两处只由视图 `hooks/` 文件证成）。

唯一的映射例外是生成物：`types/generated/bindings` 的 import 不丢弃，而是映射为命令面依赖 → `Desktop.GeneratedBindings`（`desc` 写明「经生成的 IPC 绑定」）。这是前端依赖命令面的唯一合法边来源（前端 → 生成物；生成物 → 后端那一段不声明，理由见下）。

该映射**有主 ⇒ 兑现**：`src/types/generated/` 由 `Desktop.GeneratedBindings` 持有（`api = none`、`entry = "none"`、零关系出边），扫描解析出目标文件后按 `Owner::Element` 归属，命令面边不再落 `observations[].unfulfilledDeclaration`。上游生成链（`GeneratedBindings → Shell`）不是 `import` 事实、**不声明**——声明即永久 `unfulfilledDeclaration`，要表达它须先有「生成链对账」判据（`bindings.ts` 的 invoke 串集 ↔ `#[tauri::command]` 名集），属独立能力。

## 8. 已知缺口与修改纪律

- **归属兜底**：顶层 `src/hooks` / `src/lib` / `src/types` 与 `components/file/**` 不建独立元素，但文件不悬空——归属落到包根 `Desktop`，其 import 计入 `Desktop` 端点（`Desktop → Desktop.GeneratedBindings` / `Desktop → Desktop.Components.Ui`）。要为某一目录建独立元素，须按第 2 节判据新增档位，属改本能力。
- **已知缺口（vendored 上游）**：`crates/tools/specta-zod-patched` 是 vendored 上游 exporter（`[package] name = "specta-zod"`，补丁面与跟版核对登记在 `desktop-ipc-type-bindings`），尚未建元素；其文件由包根 `Backend` 兜底归属。补齐须新增 crate 元素，或等上游合入对应能力后整目录删除（届时判据自然归零）——两条路都属独立变更，故只登记。

  **该缺口的可读症状**：`src/bindings/zod.rs` 的 `use specta_zod::Zod;` 会解析到 vendored 目录，归属落到包根 `Backend`，于是产出一条 `Backend.Shell → Backend` 的未声明依赖（`warn`）。**这条边不能靠补声明消掉**——`Shell` 是 `Backend` 的后代，声明即 `dependsOnAncestor` 停摆；唯一出口是给该 vendored crate 建元素（独立变更），或按上段整目录删除。MUST NOT 把它读成「多了一条架构依赖」。
- **已知缺口（判据无档）**：`components/file/file-viewer.tsx` 没有独立元素（归属落 `Desktop`）——第 2 节三层表只有 `components/agent/*` 与 `components/standard/*.tsx` 两档，没有 `components/<其它目录>` 档。**补它须改本能力：新增 `components/<其它目录>` 粒度档**（连带决定该档是否排除 barrel / hooks），故只登记。
- **已知缺口（判据命中未建元素）**：`views/architecture/agent/`（`archi-chat-composer.tsx` / `archi-chat-panel.tsx` / `hooks/use-archi-chat.ts`）已命中第 2 节的视图内子域判据，但模型未建 `Desktop.Views.Architecture.Agent`。补齐属独立变更（元素面同批变更），不在判据变更之外顺手加。
- **已知缺口（边面）**：前端仍有若干已建元素之间的跨元素 `import` 未声明（名单与条数由 `archi_drift` 的 `undeclaredDependency` 现算，本记录不复述）。它们**全部是「子 → 祖先」形态**，声明即 `dependsOnAncestor` 停摆，故不能靠补声明消掉，只有两条出口：
  1. **「子 → 包根 `Desktop`」**：`Shell`、`components/agent/**` 的各元素、`Standard.Dailog` / `Drawer`、各视图与视图内子域，凡 import `@/lib/**`、`@/hooks/**`、`@/types/dto` 或 `components/file/**` 的——这些文件按第 7 节归属包根，而包根是所有前端元素的祖先。出口只有一条：为共享层立兄弟元素（`Desktop.Lib` / `Desktop.Hooks` / `Desktop.Types` / `Desktop.Components.File`），属改第 2 节粒度判据的独立变更。
  2. **「叶回引自己的目录模块」**：典型为 `Components.Agent.AgentMessages → Components.Agent`（`./message-cards/user-message`）、`Components.Agent.ToolCards → Components.Agent`（`./config-apply-scope`）、`Views.Changes.Flow → Views.Changes`（`../hooks/*`）——补齐须先把被引文件搬出父目录（或把被引逻辑下沉为视图内直属文件），属改代码分层。

  同条附一处反向缺口：`Views.Changes.Agent → Components.Ui` 已声明而扫描面无证据（该目录只有测试文件 import `@/components/ui/resizable`），现由 `config.json` 的 `ignore` 条目留痕豁免（`suppressed = 1`）；清除或保留须与代码分层一并定。
- **覆盖判据第 4 档（生成物中继）**：`Desktop.GeneratedBindings` 的判据 = `path` 恰为生成目录 `./packages/desktop/src/types/generated/`、`api = none`、`entry = "none"`、零关系出边（只作 `to`）。生成物是唯一真相：手写契约、模块入口与生成链都会漂，故它只持有归属、不承担判定——命令面边以 `Owner::Element` 命中即兑现。
- **上游生成链不声明**：`GeneratedBindings → Shell` 不是 `import` 事实，声明即永久 `unfulfilledDeclaration`；要表达它须先有「生成链对账」判据（`bindings.ts` 的 invoke 串集 ↔ `#[tauri::command]` 名集，零格式转换），属独立能力，不在基线内顺手加。
- **漂移纪律**：新增 / 删除 crate、视图、视图内子域、共享组件，或新增跨元素 `import` 依赖时，同一 change 内必须同步模型（元素 / 关系 / `path`），MUST NOT 留待「下次整理」。
- **修改纪律**：偏离判据（例如想给 crate 内部模块建元素、想让容器随手连边、想按「语义上该有」补边）必须改本能力的 requirement，不得就地加元素或加边；模型是数据资产，判据是它的唯一合法性来源。
