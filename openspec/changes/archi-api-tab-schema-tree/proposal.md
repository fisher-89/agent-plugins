# 提案: archi-api-tab-schema-tree

> **变更**: archi-api-tab-schema-tree（explore 标题「架构「公共面」页签：schema → 接口/类型清单的渐进展开」）
> **日期**: 2026-12-08
> **状态**: draft（requirement 轮；explore 的两处用户裁定——入向 + 名字级、零后端——已落地，遗留小裁量在本轮一并锁定）
> **来源**: 本 change 目录 `explore.md` 全篇——§0 占位符位置、§1 现有数据面、§2 外部依赖的两种读法、§3 三种数据源方案、§4 细节树草案（代价对照）、§5 用户裁定、§6 定稿设计（含 §6.5 组件契约与 §6.6 遗留裁量）。事实锚点已按本仓当前代码复核（版本号与文件行号两处校正见 §提案七）。
> **性质**: **纯前端呈现轮**——把右栏第三个分段的占位换成「接口清单的入向展开」。零后端、零 DTO、零命令、零绑定、零生成物、零拓扑改动；数据全部来自画布已在手的两份载荷（右栏已调过一次的 `archi_module` 与父级已取的 `graph.relations`）。
> **不含（范围收口，出现 diff 即误改）**：
> ① **不做方案 B / C**——不新增 `archi_api_detail` 一类命令、不动 `ArchiModuleDetail` 载荷、不新增 DTO（方案 C 会加剧 agent 上下文成本，与 `desktop-archi-agent` 的上下文纪律正面冲突）；
> ② **不做签名 / 字段 / 枚举取值 / 出向 `$ref`**——该粒度不在 `ArchiInterfaceAsset` 里，要拿必须新增后端面；本轮裁决是名字 + 依赖模块清单；
> ③ **不出「入口」第 4 组**——`detail.resolvedEntry` 零后端改动即可用，但本轮定为最小版，显式排除；
> ④ **不改文档段**——`文档 / 接口契约 / 接口代码` 三个文件页签文案与行为逐字不动（用户裁定先用它核对数据）；改名只发生在上一级分段；
> ⑤ **不改后端 `abstract` 的 `INTERFACE_*` 常量**——`INTERFACE_ABSENT` / `INTERFACE_BLANK` / `INTERFACE_UNREADABLE` 等陈述的是「接口资产」而非页签，改写会波及 dto / golden 测试，收益不抵成本；
> ⑥ **不渲行内判据红字**——「被声明使用但不在公共面」是 `apiFindings` 的活，不在本分段；
> ⑦ **零写面**——不改 `gate`、不触生成物、不调 `archi_generate`；本相位 MUST NOT 写接口定义（`.schema.json`）。

---

## 问题

### 一 · 右栏三分段里唯一没做完的那一段

`packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx:114` 起是右栏 `CardContent` 的三分段：

```tsx
<TabsTrigger value="doc">文档</TabsTrigger>
<TabsTrigger value="api">接口</TabsTrigger>                        {/* ← 本次要做的分段 */}
<TabsTrigger value="relations">关系图</TabsTrigger>
...
<TabsContent value="api">
  <div className="p-5">敬请期待</div>                              {/* ← 唯一占位 */}
</TabsContent>
```

规格把该段明文登记为「本期占位」（`openspec/specs/desktop-archi-canvas/spec.md:21`，Module Contract 表内另有两处同义行），所以这件事 = 改规格 + 补组件，不是「补一个卡片」。

### 二 · 数据早就解析好了，前端一个字都没消费

`archi_module` 的载荷里，`assets.interface` **已经是「解析 schema 得到的接口 / 类型清单」**：`dto::interface_asset` 真的读盘、解 JSON，分出 `ops`（`properties` 里带 `x-function` 的键）/ `types`（`$defs` 非透传）/ `reexports`（透传）+ `categories`（`def_shape` 六形分布：`class` / `enum` / `variant` / `scalar` / `object` / `reexport`）+ 一句 `abstract` 判读（七条静态常量）。右栏的 `useArchiModule` 每次聚焦都在调这条命令 —— **载荷已经在手，前端零消费**（全仓 `grep assets` 零命中，只有测试夹具在抄它）。

⇒ 这一屏要做的不是「取数」，是「把已解析好的清单按整体到细节呈现」。

### 三 · 「外部依赖」有两种完全不同的读法，只有一种本轮付得起

| 读法 | 数据在哪 | 代价 |
|---|---|---|
| **出向**：`schema` 里跨元素的 `$ref`（「我依赖谁」） | `.schema.json` 正文 | 要后端解析前缀→FQN 反查（`$ref` 递归收集目前是 `schema.rs::collect_refs` 私有） |
| **入向**：模型 `relations` 反查（「谁声明用了这个名字」） | `graph.relations`，**前端一行 filter** | 零后端、零 invoke |

用户裁定取**入向**。两侧还能对上：父 schema 的透传项本来就有目标元素 FQN（`Contract.reexports: Map<名, 目标 FQN>`），但 `ArchiInterfaceAsset.reexports` 只出名字、把目标丢了 ⇒ 「透传 → 目标模块」要显示必须动后端，本轮排除。

### 四 · 同名撞车：两级都叫「接口」

改名前同一块 `CardContent` 里有两个层级的「接口」：分段叫「接口」，文档段里的文件页签叫「接口契约」/「接口代码」。命名撞车不只是文案问题——它掩盖了分段真正的语义：`ops` + `types` + `reexports` 三张表的并集 = **本模块对外暴露的名字集合**，而规格给 schema 资产的原话正是「这条边跨过去时接触面长什么样」（`desktop-archi-api/spec.md:16`）。分段名取「公共面」是与规格措辞同源，不是新造词；顺带把两级撞名解开（文档段本来就不动）。

### 五 · 一句话

**问题不是「少一个组件」，而是「已经解析好的接口清单没有任何呈现面，而唯一能零成本呈现的那一段是占位」**。处置必须同时说清三件事：分段叫什么（公共面，且内部键与文档段页签不动）、依赖从哪读（模型关系的入向反查，不是 schema 的 `$ref`）、做到什么粒度为止（名字 + 依赖模块清单，签名与字段显式留给后端加厚那一轮）。

---

## 提案

### 一 · 分段换名「公共面」，内部键与文档段不动

| 项 | 现状 | 本提案 |
|---|---|---|
| `TabsTrigger` 文案 | 「接口」 | 「公共面」 |
| `Tabs` `value` | `"api"` | **逐字保留 `"api"`**（不出线、不被任何断言消费；新组件文件名与它咬合） |
| 文档段文件页签 | `文档` / `接口契约` / `接口代码` | **逐字不动**（用户裁定先用它核对数据） |
| 后端 `INTERFACE_*` 静态常量 | 「接口未写…」「接口面留白…」等 | **逐字不动**（陈述的是接口资产，不是页签） |
| 段序 | 文档 / 接口 / 关系图 | 文档 / **公共面** / 关系图 |

改名是**文案面**，不是行为面：`value` 不变 ⇒ 缺省段、受控态与既有测试的选段方式全部不受影响。

### 二 · 数据面：零新 invoke，两份载荷已在手

```
ArchitectureDashboard
  ├─ const relations = graph.relations        ← 已取，已作为 inspector.relations 传入
  └─ ArchitectureNode（props.setFocusOverride 已在顶层）
        └─ ArchitectureNodeViews
             const module = useArchiModule(root, focused.fqn)   ← 已调，文档段在用
             ├─ TabsContent value="doc"      → FileViewerBlock（不动）
             ├─ TabsContent value="api"      → <ApiPanel asset={module.detail?.assets.interface ?? null}
             │                                          loading / error
             │                                          relations={inspector.relations}
             │                                          fqn={focused.fqn} onFocus={setFocusOverride} />
             └─ TabsContent value="relations" → NodeRelationGraph（不动）
```

`ApiPanel` **不需要 `root`**：本轮没有 `read_file` 通路（「打开 schema 原文」由文档段承担）。

### 三 · 反查纯函数单点（`lib/surface-usage.ts`）

```
surfaceUsage(relations, fqn) -> { apis: Map<名, 声明者FQN[]>, types: Map<名, 声明者FQN[]> }
```

- 过滤 `to === fqn` 的声明，按 `relation.apis` / `relation.types` 两张清单摊平；声明者去重 + 字典序；零 IO、零命令、确定性。
- **查表规则**：`ops` → `apis`；`types` **与** `reexports` → `types`（模型侧只有这两张清单，透传键在模型里同样是「类型 / 定义名」）。
- 抽成纯函数而不是内联 `useMemo` 的理由：边界值得单测（同名跨两张表、同 `from` 重复写、空 `relations`），与 `lib/fqn.ts` 同款待遇；且它被组件真实消费，不触 knip 的「仅测试引用」红线。
- **`$ref` 不是依赖**：schema 里任何跨元素 `$ref` 都不等同于「模块依赖声明」，反查只读模型关系。这也是用文档段原文对拍时最容易踩的坑（依赖 N 在 schema 里数不出来）。

### 四 · 四层渐进展开（摘要 / 组 / 名字 / 模块）

```
公共面
├─ 第 0 层  摘要（常显）   abstract 一句 · path · bytes · [class 2][enum 1][object 2]…
├─ 第 1 层  三组（缺省折叠，标题带计数）   操作 (3) / 类型 (5) / 透传 (2)
├─ 第 2 层  名字行（缺省折叠）            load  依赖 2 / save  无模块声明使用
└─ 第 3 层  模块清单（点开才渲）           App.Core · App.Infra（短名 + title 全 FQN，点击切聚焦）
```

- 组内空 → 整组不渲（不渲「0 个」的空组）。
- 组缺省折叠的理由：一个 schema 可能有二三十个 op，首屏只该出「摘要 + 三个计数」——这正是「从整体到细节」。
- 折叠件复用元素树同款原语（`Collapsible` + `ChevronRightIcon` rotate + ghost 按钮），不引新交互范式。
- 模块行 = 聚焦入口（与左栏元素树 / 文件树同一语义），短名经 `lib/fqn` 的 `shortName` 单点，全 FQN 进 `title`。

### 五 · 空态矩阵：四态、判据全读现成字段

| 情形 | 判据 | 呈现 |
|---|---|---|
| 取数中 | `loading && asset === null` | 「读取中」 |
| 取数失败 | `error !== null` | 行内错误原文（不波及画布与左栏） |
| schema 不在盘 | `present === false` | 一行 `abstract`（后端常量「接口未写…」） |
| 在盘但三组全空 | `present && ops/types/reexports 皆空` | 一行 `abstract`（「接口面留白…」或「接口文件不可解析…」） |
| 正常 | 三组至少一组非空 | 四层展开 |

两条判据纪律：

- **③ 与 ④ 不分支**：「不可解析」与「留白」在载荷里**同形**（三数组皆空、`present` 皆真），唯一区分手段是 `abstract` 的文案；判别已由后端给出，本页 MUST NOT 新增字面量判据。将来若要在 UI 上真分叉，须改后端（`abstract` 换枚举位），不在本轮。
- **不按 `api.status` 分叉**：`api = none` 而 schema 在盘是越界态，照渲、照报事实（与 `desktop-archi-contract-panel`「元素信息面板契约段」的「不按 `api.status` 分叉」同一口径；越界本身由判据面报 `apiUnexpected`）。这也与后端对坏 JSON 的**容忍口径**一致：`interface_asset` 不 `Err`（`archi_module` 是导航面，坏文件不能连拓扑都看不见），页签因此照渲一行判读而不是空白。

### 六 · 改动面与不变面

| 面 | 结论 |
|---|---|
| 新增 | 公共面分段组件（纯展示 + 反查派生，零 effect 零 invoke）+ 反查纯函数（派生单点） |
| 改 | 右栏分段容器三处：分段文案、占位换组件、解构多取一个 `relations` |
| **零改动** | `architecture-dashboard.tsx`（`relations` 与 `setFocusOverride` 已在既有 props 内）、`use-archi-module.ts` 与其余五个 fetch hook、`lib/fqn.ts` / `lib/marks.ts` / `lib/drift-marks.ts`、两态面板（`ModelInfo` ⇄ `RelationInfo`）、文档段三页签、关系图段、左栏三视图 |
| 后端 | 零：DTO / `abstract` 常量 / 命令 / 绑定 / 生成物全零 diff |

### 七 · 与 explore 的收口（含两处实测校正与四处遗留裁定）

| 项 | explore 状态 | 本提案 |
|---|---|---|
| 数据源方案 | A / B / C 三案 | 定稿 **A（纯前端派生）**：零后端、零 IPC，代价是「只到名字级」——该代价被显式接受并写进范围边界 |
| 依赖方向 | 已裁：入向 | 定稿：模型关系反查；`ops` 查 `apis`，`types` / `reexports` 查 `types`；计数按声明者去重；MUST NOT 读 `$ref` |
| 叶子粒度 | 已裁：名字 + 依赖模块清单 | 定稿；名字级的签名 / 字段 / 逐条形态徽标 / 行内红字全部排除（摘要层的形状分布计数保留——那是聚合量，不是逐条形态） |
| 段名 / 内部键 | 已裁：段名「公共面」、`value` 保留 | 定稿；并补一条纪律：文档段三页签 MUST NOT 随改名变化 |
| 文件名与落点 | `components/dashboard/api-panel.tsx` | 定稿；反查函数按 explore §6.5 落 `lib/surface-usage.ts` |
| **改动文件数** | explore §6.4 记「2 个前端文件」 | **校正**：2 个是「改动点」不是「文件数」——净新增 2 个源文件（分段组件 + 反查纯函数）+ 1 个改动源文件（分段容器）+ 测试 2 新增 1 修改。explore 的 §6.4 表格自身已把反查写进 §6.5，两处合起来才是完整落点 |
| **版本号** | explore 未记 | **补定**：`packages/desktop/package.json` 现为 `0.7.50` ⇒ 本轮 `0.7.50 → 0.7.51` |
| 组名 | 三个候选 | 定稿 **操作 / 类型 / 透传**（`ops` 的领域词是 `ContractOp`） |
| 「入口」第 4 组 | 记为可选增量 | 定稿：**本轮不做**（`resolvedEntry` 留在载荷里，下轮零后端可加） |
| `bytes` 格式化 | 建议 `${bytes} B` | 定稿：直接 `${bytes} B`，不新造格式工具（仓库无现成字节格式化器） |
| 空态 ③ / ④ 是否分叉 | 记录为「同形」 | 定稿：不分叉，都只渲 `abstract`；分叉须改后端，不在本轮 |

---

## 能力

### 新增能力

**无。** 载体是既有能力：右栏分段面归 `desktop-archi-canvas`（它已经拥有「三个分段视图」与两态面板的契约）。

### 修改的能力（一项）

| 能力 | delta | 改什么 |
|---|---|---|
| `desktop-archi-canvas` | **MODIFIED ×1 + ADDED ×1** | ① MODIFIED「单一画布组件与两处挂载点」：`CardContent` 三段的声明序改为「文档 / 公共面 / 关系图」，占位句换成「承载接口清单四层渐进展开（摘要 / 组 / 名字 / 模块）」的指路，另加一条「分段名与内部键分离」纪律（`value` 保留 `"api"`、文档段页签 MUST NOT 随动）；基线 8 个 scenario 逐字保留，追加 1 个（分段名换面且内部键与文档段页签不动）⇒ 9 个。② ADDED「公共面分段（接口清单的入向展开）」：三组定义 / 入向反查与查表规则 / 反查单点 / 四层与缺省折叠 / 模块行即聚焦入口 / 四态早退（③④ 同形不分支）/ 不按 `api.status` 分叉 / 范围边界 / testid 清单；10 个 scenario |

### 零 delta 的能力（出现 spec diff 即误改）

| 能力 | 理由 |
|---|---|
| `desktop-archi-agent` | `archi_module` 的工具契约零改动：本轮只是「前端开始消费既有 `assets.interface`」，载荷形状、`reading` 指引、`cap_result` 预算逐字不变 |
| `desktop-archi-api` / `desktop-archi-api-check` | 接口定义与 `archi_api` 三动作零改动；`.schema.json` 零写入（本相位无写权，且新分段无导出承诺） |
| `desktop-archi-contract-panel` | 契约视图两轴、`archi_api_check` / `archi_api_generate` 语义、元素面板契约段零改动；文档段三文件页签（`文档` / `接口契约` / `接口代码`）的契约在该能力，本轮不动 |
| `desktop-archi-file-tree` | 左栏文件 / 元素两视图、分段切换语义、`FileTreeMark` 五值零改动 |
| `desktop-archi-model` / `desktop-archi-drift` / `desktop-archi-gate` | 模型格式、投影、判据、门禁零改动；反查只读既有 `ArchiRelation`（`apis` / `types` 两张清单已在 DTO 里） |
| `desktop-ipc-type-bindings` / `desktop-app-shell` | 零 DTO 变更 ⇒ 零 `specta::Type`、零命令、零 `bindings:export` |
| `desktop-frontend-module-entry` | 模块入口仍只导出一名组件；新分段与反查函数是元素内部件，MUST NOT 进 `index.ts` |
| `desktop-standard-components` | 折叠 / 徽章 / 按钮全部复用既有原语，不新增到标准件集合 |
| `desktop-phase-prompts` | 14 份角色 prompt 零改动（本轮无工具面变化） |
| `repo-archi-model` | 本仓模型内容零改动（54 元素 / 142 关系、`gate` 全 `off`、`structuralErrors` 空） |

---

## 变更范围

### 涉及模块

| 模块 FQN | kind | 预期 path | 本 change 的触点（能力级） |
|---|---|---|---|
| `Desktop.Views.Architecture` | module | `./packages/desktop/src/views/architecture/` | ① 右栏三分段之一由占位换为「公共面」（新增分段组件 + 新增反查纯函数 + 分段容器三处接线：文案 / 占位换组件 / 多取一个 `relations`）；② 该元素的模块文档补初稿（新增「公共面分段」段、部件地图两行、撤掉「接口 tab 是显式留白」一条）；③ 分段面的测试与断言（组件用例新增、面板级分段名断言补一条、反查纯函数用例新增） |

> **登记预测**：`path` / `entry` 零改动（新文件落在既有 `path` 覆盖范围内）；零新增元素、零新增关系 ⇒ 拓扑**零改动**。若后续登记轮回填名字清单，`Desktop.Views.Architecture → Desktop.GeneratedBindings` 这条既有边的 `types` 会出现接口摘要与关系投影两个类型名（由新分段读取）——**本相位只记预测、不回填**。
> **版本纪律**：`packages/desktop/package.json` patch +1（`0.7.50 → 0.7.51`）。该文件不属任何元素的 `path` 覆盖（`Desktop` 只到 `src/`），故不进上表；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随，`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动。

### 禁止修改模块

| 模块 FQN | 预期 path | 为什么必须零 diff |
|---|---|---|
| `Backend.Core.Archi` | `./packages/desktop/src-tauri/crates/core/archi/` | 接口清单的解析已在 `assets.interface` 里做完（`ops` / `types` / `reexports` / `categories` / `abstract`，末者由 `INTERFACE_*` 常量给出）；本轮不新增 DTO 字段、不改 `abstract` 文案、不动 `dto::interface_asset` 的坏 JSON 容忍口径 |
| `Backend.Infra.ArchiRuntime` | `./packages/desktop/src-tauri/crates/infra/archi/` | 漂移判定与门禁执行体零改动（本分段不新增判据 kind、不派生任何标记） |
| `Backend.Shell` | `./packages/desktop/src-tauri/src/` | IPC 命令清单与签名零改动（本分段零新命令） |
| `Desktop.GeneratedBindings` | `./packages/desktop/src/types/generated/` | 生成绑定零改动：零 DTO 变更 ⇒ MUST NOT 跑 `bindings:export`，`bindings.ts` / `bindings.zod.ts` 逐字节不变 |
| `Desktop.Components.Ui` / `Desktop.Components.Standard` | `./packages/desktop/src/components/ui/`、`./packages/desktop/src/components/standard/` | 折叠 / 徽章 / 按钮全部消费既有原语；本分段 MUST NOT 往原语层或标准件层加组件、改样式 |

### 架构写面（拓扑 / 登记 / 文档）

| 面 | 本相位处置 |
|---|---|
| 拓扑（元素 / `kind` / 层级 / 关系） | **零改动**：新面是 `Desktop.Views.Architecture` 的内部分段，无独立公共面（拆出去只会多一个无消费者的元素）；不新增元素、不新增关系 |
| 登记（`path` / `entry` / `relation.apis`） | **零改动**：`path` / `entry` 不变；`relation.apis` / `types` 的回填属后续登记轮，本相位只留预测（见上） |
| 模块文档（理由） | 初稿落在 `.dev-team/architecture/models/Desktop/Views/Architecture.md`（路径经 `archi_module` 取）：新增「公共面分段」一段（三张表并集的含义、入向反查与 `$ref` 的区分、四层与折叠缺省、四态与不按 `api.status` 分叉、范围边界）、部件地图补两行、把「接口 tab 是显式留白」一条换面为指路。MUST NOT 列导出名 / 签名 |
| 接口定义（`.schema.json`） | **本相位不写**（接口真值来自代码，归下游契约相位）；预期零变化——新分段无导出承诺，本元素接口面仍留白 |
| 生成物（`.i.*`） | 预期零变化；**MUST NOT 调 `archi_generate`** |

---

## 验收标准

1. **AC-1 · 分段换名且内部键不动**：右栏三段名依次为「文档」「公共面」「关系图」；第三段的 `Tabs` `value` 逐字仍是 `"api"`；`getByRole('tab', { name: '公共面' })` 命中、`name: '接口'` 零命中（补在挂整棵 `ArchitectureNode` 的 `architecture-panel.test.tsx`，否则文案会静默漂移）；文档段三文件页签（`文档` / `接口契约` / `接口代码`）文案与行为逐字未变。
2. **AC-2 · 零新 invoke**：新分段的数据全部来自右栏既有 `useArchiModule` 载荷与父级既有 `relations`；组件内零 `commands.*` 调用、零 `useEffect`、零间隔器；聚焦切换后 `archi_module` / `archi_relation` / `archi_graph` 的调用计数不变（用例以调用计数断言）。
3. **AC-3 · 三组与计数**：组序恒为 操作（`ops`）→ 类型（`types`）→ 透传（`reexports`）；空组整组不渲；组标题带计数；摘要层常显（`abstract` + `path` + `bytes` + `categories` 逐形状徽章，形状按 `categories` 字典序）。
4. **AC-4 · 入向反查分表且单点**：`ops` 名只查 `relation.apis`，`types` 与 `reexports` 名只查 `relation.types`；计数 = 去重后的声明者元素数；反查逻辑只存在于 `lib/surface-usage.ts`（组件内零第二份过滤）；反查零读 schema `$ref`。
5. **AC-5 · 四层与聚焦语义**：组与名字行缺省折叠（首屏零名字行）；点名字按载荷原序展开；模块行为相对本元素收窄的短名 + `title` 全 FQN；点模块行恰触发一次聚焦切换且零取数；零依赖名字行呈「无模块声明使用」（不写「依赖 0」、不渲展开入口）。
6. **AC-6 · 四态早退**：取数中 / 取数失败 / `present === false` / 三组全空各有 testid（`archi-api-loading` / `archi-api-error` / `archi-api-empty`）；后两态渲染结构完全一致，都只渲 `abstract` 一行；取数失败只落本分段，画布与左栏三视图照常渲染。
7. **AC-7 · 越界态与范围边界**：`api = none` 而 schema 在盘的元素照渲三组；渲染产物零签名 / 参数 / 字段 / 枚举取值、零判据红字、零漂移标记、无「入口」组。
8. **AC-8 · 零外溢**：`architecture-dashboard.tsx` / 六个 fetch hook / `lib/fqn.ts` / `lib/marks.ts` / `lib/drift-marks.ts` / 两态面板 / 关系图段 / 左栏三视图全零 diff；模块入口 `index.ts` 仍只导出那一支，MUST NOT 新增导出（knip 判红即违约）。
9. **AC-9 · spec 形态**：delta 恰一个能力目录（`desktop-archi-canvas`），含 `## MODIFIED Requirements` ×1（基线整段拷贝后仅两处实质变化：三段名单 + 占位句；8 个 scenario 逐字保留 + 追加 1 个 ⇒ 9 个）与 `## ADDED Requirements` ×1（10 个 scenario）；每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（标记恰 4 个 `#`）；`## Module Contract` 四类表齐备（新组件 / 新纯函数 / 改动的分段容器 / 零改动面 + 测试增量）。
10. **AC-10 · 零后端与版本**：`git diff --name-only` 零命中 `src-tauri/**`、`src/types/generated/**`、`models/**/*.schema.json`、`.i.*`；`archi_drift` 仍 54 元素 / 142 关系、`structuralErrors` 空，且 `git status` 零命中 `graph/model/**`（拓扑与登记面零 diff）；`package.json` patch +1（`0.7.50 → 0.7.51`）、`src-tauri/Cargo.toml` 逐字不变。
11. **AC-11 · 架构写面**：拓扑与登记零改动（零新增元素 / 零新增关系 / `relation.apis` / `types` 未回填）；`Desktop.Views.Architecture` 的模块文档初稿在位（「公共面分段」段 + 部件地图两行 + 撤掉「接口 tab 是显式留白」一条），文档内零导出名 / 零签名。

---

## 风险

| # | 风险 | 影响 | 处置 |
|---|---|---|---|
| R1 | **反查口径被读成「schema 的 `$ref`」** | 用户拿文档段原文对拍时发现「依赖 N 数不出来」，误以为数据错 | spec 与模块文档都写明：依赖角标只读模型关系，`$ref` 不是依赖声明；对拍口径写进模块文档（操作 / 类型 / 透传三个计数可机械数，依赖 N 数不出来） |
| R2 | **两级「接口」撞名复发** | 分段与文档段页签再次同名，用户分不清「哪一层的接口」 | 分段改「公共面」并在 spec 写明改名目的；文档段页签显式划为 MUST NOT 随动；AC-1 双钉 |
| R3 | **空态 ③④ 被读成同一件事**（留白 vs 不可解析） | 用户看不出「该写接口」还是「书写坏了」 | 两者都只渲后端 `abstract` 一行——它本身把读法写清（留白 vs 「用 `archi_api` 的 `check` 看诊断」）；要真分叉须改后端（`abstract` 换枚举位），已在 spec 明写不在本轮 |
| R4 | **首屏信息过载**（一个 schema 二三十个 op） | 分段一打开就是一屏名字 | 组与名字行**两层缺省折叠**，首屏只出摘要 + 三个计数；折叠件复用元素树同款，零学习成本 |
| R5 | **反查逻辑写两份**（计一处、列清单一处，或组件内联一份过滤） | 角标与清单长期漂移 | 反查单点在 `lib/surface-usage.ts`（spec 明写 MUST NOT 内联第二份）；AC-4 断言 |
| R6 | **越界态被当成 bug 隐藏**（`api = none` 却 schema 在盘） | 事实被 UI 掩盖，`apiUnexpected` 判据失去可见性 | 不按 `api.status` 分叉：分段照渲、照报事实；越界归判据面报（与契约面板同一口径）；AC-7 钉住 |
| R7 | **有人顺手把新面拆成新元素或加导出** | 多一个无消费者的元素 / 虚增公共面（knip 判红） | 本提案与 spec 都写明「内部分段、无独立公共面」；AC-8 断言入口导出面不变；模块文档「不变量」段已有同一条纪律 |
| R8 | **透传项显示不出目标元素被当成缺陷** | 用户期待「透传 → 目标模块」，本轮只能给「谁用了这个透传名」 | 载荷只出名字（目标 FQN 在 `Contract.reexports` 里但未进 DTO）；范围边界条显式写明，加厚方案留下轮（要动后端） |
| R9 | **`bytes` 等单位随手上格式化工具** | 新造判据 / 依赖，与 `lib/token.ts` 的定位混淆 | 直接 `${bytes} B`；不做格式化抽象，后续真要统一再说 |
| R10 | **文档段被顺带改掉**（改名波及「接口契约 / 接口代码」） | 用户失去了对拍界面，本轮唯一的核对手段没了 | 用户已裁定文档段一个字不动；spec 写 MUST NOT 随动；AC-1 断言三页签文案未变 |
