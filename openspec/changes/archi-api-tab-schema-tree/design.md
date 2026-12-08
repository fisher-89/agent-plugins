# 设计: archi-api-tab-schema-tree

> **变更**: `archi-api-tab-schema-tree`（右栏第三个分段「接口」→「公共面」：把已解析好的接口清单按「摘要 → 组 → 名字 → 声明使用它的模块」四层渐进展开，依赖角标由模型关系入向反查，全程零新增 invoke）
> **输入**: 本目录 `proposal.md`（定稿，纯前端呈现轮）、`explore.md`（§1 现有数据面 / §2 两种依赖读法 / §4 细节树草案 / §5 用户裁定 / §6.5 组件契约）、`specs/desktop-archi-canvas/spec.md`（MODIFIED ×1 + ADDED ×1）、结构先例 `archive/2026-12-07-archi-module-fuzzy-fallback/{design,tasks}.md`
> **性质**: **纯前端呈现轮**——净新增 2 个源文件（分段组件 + 反查纯函数）+ 1 个改动源文件（分段容器三处接线）+ 版本 patch。零后端、零 DTO、零命令、零绑定、零生成物、零拓扑、零登记。数据全部来自右栏已在手的一份 `archi_module` 载荷（`detail.assets.interface`）与父级已取的关系清单（`inspector.relations`）。
> **起手读数**（本 worktree 实测）：`archi_module Desktop.Views.Architecture` = `kind: module` / `path: ["./packages/desktop/src/views/architecture/"]` / `api = { status: declared, contractPath: …/Desktop/Views/Architecture.md, schemaPath: …/Architecture.schema.json, generatedPath: null }` / `resolvedEntry = { path: null, absence: "undeclared" }`（**未声明入口**）/ `assets.interface` = 空 schema 在盘（`present: true`、`bytes: 436`、三数组空、`abstract` = 「接口面留白（schema 在盘且无 op / 无类型）」）。`archi_drift` = `warnings` / `passed: true` / `modelHash: sha256:6ed97b4e…652a4662` / 元素 **54** / 关系 **142** / `byGate.off = 54` / `structuralErrors = []` / `errors = 0` / `warnings = 27`（全 `undeclaredDependency`）/ `suppressed = 1` / `apiFindings.total = 94`（`apiEntryMissing 29` + `apiUndeclared 9` + `docMissing 29` + `schemaMissing 27`，全 `warn`）/ `scan = { scannedFiles: 441, matched: 48, unmatched: 2, unresolved: 9 }`。`archi_api check`：`mismatched = []` / `orphaned = []` / `missing = []`。基线测试 `reports/baseline/summary.json` = 11849 pass / 0 fail。版本基线 `packages/desktop/package.json` = `0.7.50`。
> **落地后读数预测**：拓扑 / 关系 / `gate` / `structuralErrors` / `warnings` / `suppressed` / `apiFindings` 的**逐条清单**全部逐字不变——两个新文件落在 `Desktop.Views.Architecture` 的既有 `path` 覆盖内，它们新增的 import（`@/components/ui` / `@/types/generated/bindings` / 本元素内部件）对应的边均已在案（`Desktop.Views.Architecture → Desktop.Components.Ui` / `→ Desktop.GeneratedBindings`），不产新的 `undeclaredDependency`；`scan.scannedFiles` 随新增源文件数（含测试）上浮，`matched` 按新文件数同步上浮（新文件全部有主）。`modelHash` 逐字不变（本变更零 `graph/model/**` 改动）。
> **契约资产实况**: 模块文档 `.dev-team/architecture/models/Desktop/Views/Architecture.md` 的初稿**已在工作树**（`git status` 一个 `M`：部件地图两行 + 「公共面分段」整段 + 「接口 tab 是显式留白」换面为指路 + 不变量「派生单点」补一句）——本相位**只复核、不重写**（D-13）。接口定义 `.dev-team/architecture/models/Desktop/Views/Architecture.schema.json` **零写入**：本变更零导出面变化（元素入口仍只导出 `ArchitectureView`），接口面保持留白；本相位 MUST NOT 写 `.schema.json`（proposal §架构写面明写）。生成物 **MUST NOT** 调 `archi_generate`。
> **接口面留白 / 无可用契约**：本元素公共面（`index.ts`）仍只有 `ArchitectureView` 一名组件；其形态（解构的内联对象入参 → `React.JSX.Element`）契约词汇表达不了（元素文档「契约面留白」段已写明），新增的 `ApiPanel` 与 `surfaceUsage` 是**元素内部件**、不经入口外露 ⇒ `.schema.json` 的 `$defs {}` + `properties {}` 逐字不动。这是**判定结论**（D-12），不是漏登记。
> **落笔顺序**: 反查纯函数（`lib/surface-usage.ts`）→ 分段组件（`components/dashboard/api-panel.tsx`，消费前者）→ 分段容器接线（`architecture-node.tsx`，消费后者）→ 版本 patch → 架构写面复核 → 收口销账。硬约束：`surface-usage.ts` 先于 `api-panel.tsx`（后者 import 前者），`api-panel.tsx` 先于 `architecture-node.tsx`（后者 import 前者）；版本 patch 与三处源改动同批（仓库纪律：每个 desktop 源改动 +1 patch）。
> **测试面口径**：测试文件（`api-panel.test.tsx` / `surface-usage.test.ts` 新增、`architecture-panel.test.tsx` 修改）**不进**「变更清单」——用例内容归测试相位，其断言面由 `specs/desktop-archi-canvas/spec.md` 的「测试增量」表持有。本稿只登记源码面与契约资产。

---

## 架构组件 (Architecture Components)

### C1 · 入向反查单点：关系清单 → 名字 → 声明者（新文件 `lib/surface-usage.ts`）

- **职责**：回答「这个名字被哪些元素声明使用了」——**依赖角标与模块清单的唯一取法**。零 IO、零命令、确定性（声明者 FQN 字典序）。
- **文件**：`packages/desktop/src/views/architecture/lib/surface-usage.ts`（新增）。
- **可见性**：文件级导出（`export function surfaceUsage` / `export interface SurfaceUsage`），消费者是同元素的 `api-panel.tsx` 与测试；**不经**元素入口 `index.ts` 外露 ⇒ 不是公共面、不进 `.schema.json`。
- **依赖**：`import type { ArchiRelation } from '@/types/generated/bindings'`（只读生成绑定里的类型，零 invoke）。零 React、零 UI 原语、零 `commands.*`。
- **技术**：
  - 过滤 `relation.to === fqn` 的声明（**入向**：别人依赖我，不是我依赖别人）。
  - 按两张清单摊平：`relation.apis` → `apis` 表、`relation.types` → `types` 表；**两张表互不充抵**——同名同时出现在某条关系的 `apis` 与 `types` 里时，两表各自记该声明者，但不跨表串（查 `types` 的名字不会命中 `apis` 表）。
  - 声明者去重（同一 `from` 重复写同名 / 多条同 `from`→`to` 关系 → 只记一次），每张表的值按 `localeCompare` 字典序。
  - 键序 = 名字在关系清单里首次出现的序（组件按载荷数组原序遍历，不依赖此键序）。
- **签名（文件级导出，不进契约面）**：

  ```ts
  export interface SurfaceUsage {
    /** 操作名 → 声明使用它的元素 FQN（去重、字典序） */
    apis: Map<string, string[]>;
    /** 类型 / 定义名 → 声明使用它的元素 FQN（去重、字典序） */
    types: Map<string, string[]>;
  }

  export function surfaceUsage(relations: ArchiRelation[], fqn: string): SurfaceUsage
  ```

- **边界**：**MUST NOT** 读 schema 的 `$ref`（`$ref` 是接口内部引用关系，任何 `$ref` 都不等同于模块依赖声明，R1）；不判定「谁用了但没声明」（那是 `apiFindings` 的活）；不改写关系原文、不排序名字（名字序归载荷）。

### C2 · 公共面分段组件：四层渲染 + 四态早退（新文件 `components/dashboard/api-panel.tsx`）

- **职责**：把接口摘要载荷按「摘要 → 组 → 名字 → 模块」四层呈现，依赖角标经 C1 派生。**纯展示 + 派生**：零 `useEffect`、零 `commands.*`、零间隔器、不需要 `root`。
- **文件**：`packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx`（新增）。
- **依赖**：`@/components/ui`（`Badge` / `Button` / `Collapsible` / `CollapsibleContent` / `CollapsibleTrigger` / `ScrollArea`）；`lucide-react` 的 `ChevronRightIcon`；`@/types/generated/bindings` 的 `ArchiInterfaceAsset` / `ArchiRelation`（仅类型）；本元素 `lib/fqn` 的 `shortName`、`lib/surface-usage` 的 `surfaceUsage`。零新增第三方依赖。
- **签名**：

  ```ts
  export interface ApiPanelProps {
    /** 接口摘要载荷（元素详情未回 / 无接口资产时为 null） */
    asset: ArchiInterfaceAsset | null;
    /** 元素详情取数中（来自 useArchiModule 的 loading） */
    loading: boolean;
    /** 元素详情取数失败原文（命令 reject；只落本分段） */
    error: string | null;
    /** 父级已取的全量关系清单（入向反查的输入） */
    relations: ArchiRelation[];
    /** 本元素 FQN（反查终点 + 短名收窄的基准） */
    fqn: string;
    /** 聚焦切换（纯前端，零取数） */
    onFocus: (fqn: string) => void;
  }

  export function ApiPanel({ asset, loading, error, relations, fqn, onFocus }: ApiPanelProps): React.JSX.Element
  ```

- **渲染结构**：
  - 根恒为 `ScrollArea className="h-full" data-testid="archi-api-panel"`（四态都在根内），内容区 `flex flex-col gap-2 p-5`（沿用占位块的内边距）。
  - **四态早退，判序固定**（判据全读 props，零新字面量）：
    1. `loading && asset === null` ⇒ 一行「读取中」（`data-testid="archi-api-loading"`）。
    2. `error !== null` ⇒ 行内错误原文（`data-testid="archi-api-error"`，`break-all` + 失败色，沿 `architecture-panel` 失败块同款；失败只落本分段）。
    3. **单一空态判据**：`asset === null` 或 `asset.ops ∪ asset.types ∪ asset.reexports 皆空` ⇒ 一行 `asset?.abstract ?? ''`（`data-testid="archi-api-empty"`）。`present === false` 按 `ArchiInterfaceAsset` 的约定必然三数组皆空 ⇒ **③ 与 ④ 结构上不可能分叉**（spec 的 MUST NOT 由单一 `if` 保证，而不是靠自觉）；本支不渲组、不渲徽章、不渲名字行，也不新增任何判读字面量。
    4. 正常：四层展开。
  - **第 0 层摘要**（常显，`data-testid="archi-api-summary"`）：`asset.abstract` 一句话判读；路径与体量——`path !== null` 时渲 `path`（`break-all`）+ `·` + `{bytes} B`，`path === null` 时只渲 `{bytes} B`；`Object.entries(asset.categories)` 逐形状一枚 `Badge variant="secondary"`（`data-testid="archi-api-shape"`，文案 `{形状} {条数}`），**顺序直接取 DTO 插入序**（后端声明字典序，前端零二次排序，D-8）。
  - **第 1 层三组**（`data-testid="archi-api-group"` + `data-group`，缺省折叠）：组序恒为 操作 → 类型 → 透传；空组整组不渲（不渲「0 个」、不补占位行）。组表：

    | 组（`data-group`） | 载荷数组 | 查表 | 标题 |
    |---|---|---|---|
    | 操作（`ops`） | `asset.ops` | `usage.apis` | `操作 ({n})` |
    | 类型（`types`） | `asset.types` | `usage.types` | `类型 ({n})` |
    | 透传（`reexports`） | `asset.reexports` | `usage.types`（透传键在模型侧也只能声明成「类型 / 定义名」） | `透传 ({n})` |

  - **第 2 层名字行**（`data-testid="archi-api-name"` + `data-name`，按载荷原序、缺省折叠）：有声明者 ⇒ 整行是 `Collapsible` 触发器（`Button variant="ghost" size="sm"` + `ChevronRightIcon` rotate），行内右挂 `Badge variant="secondary"` 文案 `依赖 {n}`（`n = 声明者清单长度`，两层折叠期间恒可见）；零声明者 ⇒ **静态行**（无触发器、无 chevron、无展开入口），同位置渲 muted 文本「无模块声明使用」（**MUST NOT** 写「依赖 0」）。
  - **第 3 层模块清单**（`CollapsibleContent`，点开才渲）：逐条 `Button variant="ghost" size="sm"`（`data-testid="archi-api-dependency"`），文本 = `shortName(声明者FQN, fqn)`（相对本元素收窄）、`title` = 全 FQN、`onClick={() => onFocus(声明者FQN)}`。
  - 折叠件复用元素树同款原语（同一款 `Collapsible` + `ChevronRightIcon` rotate + ghost 按钮），不引新交互范式。
- **派生**：`const usage = useMemo(() => surfaceUsage(relations, fqn), [relations, fqn])`——组件内**零第二份过滤**（角标与模块清单同一取法，R5）。三组与名字行都是对载荷数组的 `map`，不再派生第二份清单。
- **边界**：MUST NOT 读 `apiFindings` / 漂移标记（props 里根本没有这些入参，AC-7 的「零红字」由入参面保证）；MUST NOT 按 `api.status` 分叉（组件也拿不到 `api`）；不出「入口」组（`resolvedEntry` 不在入参里）；不渲签名 / 参数 / 字段 / 枚举取值（载荷里没有）；不显示透传目标元素（`reexports` 只有名字）。

### C3 · 分段容器接线：文案 / 占位换组件 / 多取一个 `relations`（`architecture-node.tsx` 改）

- **职责**：把 `CardContent` 第三个分段从占位换成 `ApiPanel`，并让 `ApiPanel` 拿到已在手的两份载荷。
- **文件**：`packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx`。
- **依赖**：新增 `import { ApiPanel } from './api-panel'`；其余导入零变化。
- **技术**（三处，逐字对照）：
  1. `:95` 的解构 `inspector: { root, focused }` → `inspector: { root, focused, relations }`（`relations` 已在 `InspectorInputs` 内，父级 `architecture-dashboard.tsx` 零改动）。
  2. `:114` `<TabsTrigger value="api">接口</TabsTrigger>` → 文案「公共面」；`value="api"` **逐字保留**（该键不出线、不被任何断言消费，改名只发生在文案面）。
  3. `:118`–`:120` 的 `<TabsContent value="api"><div className="p-5">敬请期待</div></TabsContent>` → `<TabsContent value="api">{focused !== null && <ApiPanel asset={module.detail?.assets.interface ?? null} loading={module.loading} error={module.error} relations={relations} fqn={focused.fqn} onFocus={setFocusOverride} />}</TabsContent>`。
- **边界**：`Tabs` / `TabsList` 的声明序与其余两个 `TabsTrigger` / `TabsContent` 逐字不动；文档段三页签（`文档` / `接口契约` / `接口代码`）与 `FileViewerBlock` 调用面逐字不动；`NodeRelationGraph` 入参与调用面逐字不动；`CardHeader` 两态（`InspectorPanels`）零改动；`ArchitectureNode` 外层与 `data-testid="archi-canvas"` 零改动。`focused === null` 时整段不渲（`ArchitectureNode` 已在 `focus === null` 时整块空态早退；该守卫是类型兜底）。

### C4 · 契约资产复核（模块文档在盘、接口定义零写、拓扑与登记零改动）

- **职责**：把本变更唯一的架构写面落点（模块文档初稿）核对到位，并确认其余三个写面零写入。
- **文件**：`.dev-team/architecture/models/Desktop/Views/Architecture.md`（已在工作树，本相位只复核）；`.dev-team/architecture/models/Desktop/Views/Architecture.schema.json`（零写入）；`.dev-team/architecture/graph/model/*.toml`（零改动）。
- **依赖**：零（只读复核：`archi_module` 的 `assets.doc` 段名 + `git diff` 对照 + `git status` / 文件哈希；不调任何写工具）。
- **技术**：
  - 模块文档核对三项：① 部件地图两行（`components/dashboard/api-panel.tsx` / `lib/surface-usage.ts`）在位；② 「公共面分段」段在位且覆盖 proposal 要求的六件事（三张表并集的含义、入向反查与 `$ref` 的区分、四层与折叠缺省、四态与不按 `api.status` 分叉、范围边界、模块行即聚焦入口）；③ 旧的「接口 tab 是显式留白」一条已换成指路（不再出现「敬请期待」）。文档内**零导出名 / 零签名**（`api-panel.tsx` / `surface-usage.ts` 是文件名，允许；`ApiPanel` / `surfaceUsage` / `SurfaceUsage` / `ApiPanelProps` MUST NOT 出现）。**MUST NOT** 再补第三段、**MUST NOT** 把查表规则抄成表（判据在 spec 与代码，文档只讲为什么）。
  - 接口定义：`$defs {}` + `properties {}` 逐字不动（D-12）。
  - 拓扑 / 登记：零 `archi_element` / `archi_relation` 调用；`path` / `entry` 零改动（`entry` 保持未声明，不补、不推定）；`relation.apis` / `types` 不回填（proposal 只留预测）。
  - 生成物：`Desktop.Views.Architecture` 的 `generatedPath` 为 `null`、接口面留白 ⇒ 即使调 `archi_generate` 也不会产出；本相位 **MUST NOT** 调用（proposal 明写）。

---

## 变更清单 (Change Inventory)

> **覆盖口径**：本表逐行覆盖 proposal「变更范围 - 涉及模块 · `Desktop.Views.Architecture`」的三个触点（① 分段换面：新组件 + 新纯函数 + 容器三处接线；② 模块文档初稿；③ 分段面的测试与断言——测试文件不在本表，见文首「测试面口径」）与 AC-1–AC-11 的源码面。proposal 的 `### 涉及模块` 只有 `Desktop.Views.Architecture` 一行，与模型归属（`path` = `./packages/desktop/src/views/architecture/`）**一致**，无重分组、无静默分叉。
> **模块分组是登记层事实**：`入口` / `覆盖` 取自 `archi_module` 的 `resolvedEntry` 与 `path` 读数；`修改意图` 四值封闭，同一模块取公开面变化更强的值。
> **接口面口径**：两个新符号都是**元素内部件**（文件级导出、不经 `index.ts` 外露）⇒ 本变更**零 external 导出**；接口定义零写入（判定结论，D-12）。「公共函数 / API」与「类型定义」两表登记内部件签名，与 `.schema.json` 的留白**一致**（不是各说一套）。

### 模块 Desktop.Views.Architecture

- **入口**：**未声明**（`resolvedEntry = { path: null, absence: "undeclared", problem: "未声明 `entry`（设计阶段）…" }`）；本相位不补、不按语言约定推定（`index.ts` 是元素目录的导出面事实，不是模型 `entry`；其零增量由「零改动面」持有）。
- **覆盖**：`./packages/desktop/src/views/architecture/`
- **修改意图**：`新增行为`（右栏第三个分段从占位变为可用的四层展开面）

#### 新增文件

| 文件 | 说明 | 关联条目 |
|---|---|---|
| `packages/desktop/src/views/architecture/lib/surface-usage.ts` | 入向反查单点：过滤 `to === fqn` 的声明 → 按 `apis` / `types` 两张清单摊平 → 声明者去重 + 字典序；零 IO、零命令、确定性。`SurfaceUsage` 与本文件同址 | C1；公共函数表 `surfaceUsage`；类型表 `SurfaceUsage` |
| `packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx` | 公共面分段组件：四态早退（读取中 / 行内错误 / 空态单支）+ 四层渲染（摘要 / 三组 / 名字行 / 模块清单）；`useMemo` 消费 `surfaceUsage`；零 effect、零 invoke、不需要 `root` | C2；公共函数表 `ApiPanel`；类型表 `ApiPanelProps` |

#### 修改文件

| 文件 | 修改内容 | 说明 |
|---|---|---|
| `packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx` | ① `:95` 解构多取 `relations`；② `:114` `TabsTrigger value="api"` 文案「接口」→「公共面」（`value` 不动）；③ `:118`–`:120` 占位 `<div className="p-5">敬请期待</div>` 换 `<ApiPanel …>`（载荷 / 取数两态 / 关系清单 / 本元素 FQN / 聚焦回调五路入参）；④ 新增 `import { ApiPanel } from './api-panel'` | 分段容器的三处接线 + 一条导入；文档段三页签、关系图段、`CardHeader` 两态、`ArchitectureNode` 外层逐字不动 |

#### 契约资产

| 资产 | 路径 | 新增/修改 | 说明 |
|---|---|---|---|
| 模块文档 | `.dev-team/architecture/models/Desktop/Views/Architecture.md` | 修改（**已在工作树**，本相位只复核） | 部件地图两行 + 「公共面分段」整段 + 「接口 tab 是显式留白」换面为指路 + 不变量「派生单点」补 `lib/surface-usage.ts` 一句；文档内零导出名 / 零签名（C4 复核清单） |
| 接口定义 | `.dev-team/architecture/models/Desktop/Views/Architecture.schema.json` | **零写入** | 本变更零导出面变化（两个新符号是元素内部件）⇒ 无条目可写；`$defs {}` + `properties {}` 逐字不动。**接口面留白 / 无可用契约**（D-12）——不是漏登记；`git status` MUST NOT 命中 `models/**/*.schema.json` |
| 模型声明 | `.dev-team/architecture/graph/model/*.toml` | **零改动** | 54 元素 / 142 关系、`gate` 全 `off`；本相位零 `archi_element` / `archi_relation`；`entry` 保持未声明、`relation.apis` / `types` 不回填 |

#### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `surfaceUsage` | `packages/desktop/src/views/architecture/lib/surface-usage.ts` | 新增 | `export function surfaceUsage(relations: ArchiRelation[], fqn: string): SurfaceUsage` | 入向反查单点：返回两张「名字 → 声明者 FQN 清单」表（`apis` / `types`），声明者去重、字典序；零 IO、零命令、确定性。**元素内部件**（文件级导出，被 `api-panel.tsx` 与测试消费，不经 `index.ts` 外露 ⇒ 不进接口定义） |
| `ApiPanel` | `packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx` | 新增 | `export function ApiPanel({ asset, loading, error, relations, fqn, onFocus }: ApiPanelProps): React.JSX.Element` | 公共面分段主体：四态早退 + 四层渲染 + 入向反查派生（`useMemo`）；零 effect、零 invoke、不需要 `root`。**元素内部件**（被 `architecture-node.tsx` 消费，不经 `index.ts` 外露 ⇒ 不进接口定义） |

> `ArchitectureNode` 的导出签名与调用面逐字不变（变化只在第三个分段的渲染内容）——不构成新条目，故不进本表；行为变化由 C3 与 spec delta 的判据条持有。

#### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `SurfaceUsage` | `packages/desktop/src/views/architecture/lib/surface-usage.ts` | 新增 | `interface`：`apis: Map<string, string[]>` / `types: Map<string, string[]>`——名字 → 声明者 FQN 清单（去重、字典序）；两张表互不串表。元素内部类型 |
| `ApiPanelProps` | `packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx` | 新增 | `interface`：`asset: ArchiInterfaceAsset \| null` / `loading: boolean` / `error: string \| null` / `relations: ArchiRelation[]` / `fqn: string` / `onFocus: (fqn: string) => void`。元素内部类型（沿 `FileTreeProps` / `ContractPanelProps` 的导出形态，供测试挂载） |

#### 配置

| 配置键 | 所在文件 | 新增/修改 | 值类型 | 默认值 | 说明 |
|---|---|---|---|---|---|
| `version` | `packages/desktop/package.json` | 修改 | `string` | `0.7.50` → `0.7.51` | 每个 desktop 源改动 +1 patch；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随（字节不变），`src-tauri/Cargo.toml` 的 `version = "0.1.0"` 行 MUST NOT 随动 |

<!-- 本变更零新增配置键：无环境变量、无工作区配置项、无测试框架配置；`config.json` 三键（ignore / exclude / pathRules）零改动。 -->

### 无归属

| 文件 | 原因 |
|---|---|
| `packages/desktop/package.json` | **不在任何元素的覆盖范围内**——`Desktop` 覆盖 `./packages/desktop/src/`、`Desktop.Shell` 的 `path` 是 `src/` 下五个具体文件，包根清单文件落在两者之外；它只承载版本纪律（`0.7.50` → `0.7.51`），无模块归属。`tauri.conf.json` 跟随、`Cargo.toml` 版本行不随动（均不在本变更 diff 内） |

> 契约资产（模块文档 / 接口定义 / 模型声明）的落点按资产路径派生（`<archi_models_dir>/<分层目录…>/<叶段>.md` 与同名 `.schema.json`），不在任何元素代码 `path` 覆盖内；其归属由派生叶段 FQN 确定为 `Desktop.Views.Architecture`，故登记在该模块的「契约资产」子表，不在本段重复。

### 禁止修改文件

> 翻译口径：proposal「禁止修改模块」经 `archi_module` 的 `path`（覆盖范围）落到文件前缀；下列前缀下的**任何**文件都 MUST NOT 出现在本变更的 diff 里。括号内是关键文件（review 时逐条对照），不是白名单的穷举。

| 模块 FQN | 覆盖（翻译源） | 文件（翻译结果） | 为什么必须零 diff |
|---|---|---|---|
| `Backend.Core.Archi` | `./packages/desktop/src-tauri/crates/core/archi/` | 该前缀下全部文件；关键：`src/dto.rs`（`dto::interface_asset` 的坏 JSON 容忍口径与 `INTERFACE_*` 常量）、`src/api/**`（`.schema.json` 的解析与判据） | 接口清单的解析已在载荷里做完（`ops` / `types` / `reexports` / `categories` / `abstract`）；本轮不新增 DTO 字段、不改 `abstract` 文案、不动容忍口径 |
| `Backend.Infra.ArchiRuntime` | `./packages/desktop/src-tauri/crates/infra/archi/` | 该前缀下全部文件；关键：`src/runner.rs` / `src/api_artifacts.rs` / `src/report.rs` | 漂移判定与门禁执行体零改动：本分段不新增判据 kind、不派生任何标记、不触生成物写盘 |
| `Backend.Shell` | `./packages/desktop/src-tauri/src/` | 该前缀下全部文件；关键：`src/commands/archi/mod.rs`（九条 IPC 命令清单与签名）、`src/bindings/**` | IPC 命令清单与签名零改动（本分段零新命令、零 DTO 变更、零 `specta::Type`） |
| `Desktop.GeneratedBindings` | `./packages/desktop/src/types/generated/` | `bindings.ts` / `bindings.zod.ts` / `bindings.zod.check.ts` | 生成绑定零改动：零 DTO 变更 ⇒ MUST NOT 跑 `bindings:export`，三文件逐字节不变 |
| `Desktop.Components.Ui` | `./packages/desktop/src/components/ui/` | 该前缀下全部文件；关键：`collapsible.tsx`、`badge.tsx`、`button.tsx`、`scroll-area.tsx` | 折叠 / 徽章 / 按钮全部消费既有原语；本分段 MUST NOT 往原语层加组件、改样式 |
| `Desktop.Components.Standard` | 复合元素自身 `path` 为空（纯容器）；经子元素译为 `./packages/desktop/src/components/standard/{combobox,dailog,drawer,pagination,select,tooltip}.tsx` 六个文件 | 六个子元素路径 + proposal 给出的目录前缀 `./packages/desktop/src/components/standard/`（含未被子元素认领的 `progress-overlay.tsx` 与 `hooks/`，同受 proposal 约束） | 标准件层零改动：本分段不新增标准件、不改既有封装 |

### 零改动面（逐条销账）

| 对象 | 依据 |
|---|---|
| `components/dashboard/architecture-dashboard.tsx` | `relations` 与 `setFocusOverride` 已在传给 `ArchitectureNode` 的 props 内；两栏布局、聚焦派生、选中边逻辑逐字不变 |
| `hooks/use-archi-module.ts` | 触发条件、组合键与返回形状逐字不变；新分段只多消费一次同一份载荷（`detail.assets.interface` / `loading` / `error`） |
| `hooks/use-archi-graph.ts` / `use-archi-drift.ts` / `use-archi-file-tree.ts` / `use-archi-api-check.ts` / `dashboard/use-archi-relation.ts` | 三触发纪律与返回形状逐字不变；本分段零新增取数 |
| `lib/fqn.ts` / `lib/marks.ts` / `lib/drift-marks.ts` | 短名 / 标记样式 / 标记派生逐字不变（`shortName` 被新分段复用，不改实现） |
| `components/model-info.tsx` / `dashboard/relation-info.tsx` / `dashboard/element-tree.tsx` / `dashboard/file-tree.tsx` / `dashboard/contract-panel.tsx` | 面板段序、声明清单两组、树渲染与契约两轴逐字不变；本分段不读 `apiFindings`、不派生标记 |
| `index.ts` | 仍只 `export { ArchitectureView } from './architecture-view';`——两个新符号是元素内部件，MUST NOT 新增导出（knip 判红即违约） |
| `.dev-team/architecture/models/**/*.schema.json`（本元素之外的全部） | 零写入：本变更零导出面变化（D-12） |
| `.dev-team/architecture/graph/model/*.toml` | 拓扑与登记零改动：54 元素 / 142 关系、`gate` 全 `off`；`archi_element` / `archi_relation` 零调用 |
| `.i.rs` / `.i.ts` | 接口定义零变化 ⇒ 逐字节不变；本相位 MUST NOT 调 `archi_generate` |
| `packages/desktop/src-tauri/**` | 零后端：无 DTO / 命令 / 绑定 / 生成物改动 |
| `packages/desktop/src-tauri/Cargo.toml` / `src-tauri/tauri.conf.json` | 版本纪律：crate 版本行 MUST NOT 随动；`tauri.conf.json` 经 `"version": "../package.json"` 跟随、字节不变 |
| `openspec/specs/**` | 基线 zero-touch（delta-only） |

---

## 数据模型 (Data Model)

本变更**零持久化**：无新文件格式、无新 DTO 字段、无新配置、无数据库表、无迁移。下面描述运行期的内存形态与呈现契约——它们是本变更唯一的事实来源。

### 反查结果与查表规则

| 字段 | 类型 | 说明 |
|---|---|---|
| `SurfaceUsage.apis` | `Map<string, string[]>` | 操作名 → 声明者 FQN 清单（`relation.apis` 摊平、去重、字典序） |
| `SurfaceUsage.types` | `Map<string, string[]>` | 类型 / 定义名 → 声明者 FQN 清单（`relation.types` 摊平、去重、字典序） |
| 依赖角标计数 | `number` | `清单.length`（去重后的声明者元素数，**MUST NOT** 计关系条数） |
| 查表规则 | — | `ops` 名只查 `apis`；`types` 与 `reexports` 名只查 `types`；零命中 ⇒ 无模块声明使用 |

### 四层呈现

| 层 | 内容 | 缺省态 |
|---|---|---|
| 0 · 摘要 | `abstract` 一句 + `path`（可空）+ `{bytes} B` + `categories` 逐形状计数徽章 | 常显 |
| 1 · 组 | `操作 (n)` / `类型 (n)` / `透传 (n)`，组序固定、空组缺席 | 折叠 |
| 2 · 名字行 | 名字（载荷原序）+ `依赖 {n}` 或「无模块声明使用」 | 折叠（随组展开） |
| 3 · 模块清单 | 声明者短名（相对本元素）+ `title` 全 FQN，点击切聚焦 | 点名字才渲 |

### 四态早退矩阵

| 情形 | 判据（全读 props） | 呈现 | testid |
|---|---|---|---|
| 取数中 | `loading && asset === null` | 一行「读取中」 | `archi-api-loading` |
| 取数失败 | `error !== null` | 行内错误原文（只落本分段） | `archi-api-error` |
| schema 不在盘 | `present === false`（按 `ArchiInterfaceAsset` 约定三数组必空 ⇒ 与下一行同一判据） | 一行 `abstract` | `archi-api-empty` |
| 在盘但三组全空 | `ops ∪ types ∪ reexports 皆空` | 一行 `abstract`（与上一行**同结构、同 testid、同渲染**） | `archi-api-empty` |

> ③ / ④ **不分支**：单一 `if` 同时覆盖两态；判别已由后端 `abstract` 的文案给出（「接口未写…」vs「接口面留白…」/「接口文件不可解析…」），本组件 MUST NOT 新增字面量判据（D-4）。`api = none` 而 schema 在盘属越界态，本组件照渲（不读 `api.status`，想分叉也拿不到入参）。

### 显示形态（逐字）

| 形态 | 触发 | 文本 |
|---|---|---|
| 组标题 | 组非空 | `操作 ({n})` / `类型 ({n})` / `透传 ({n})` |
| 依赖角标 | 声明者 ≥ 1 | `依赖 {n}` |
| 零依赖 | 声明者 = 0 | `无模块声明使用`（**MUST NOT** 写「依赖 0」） |
| 体量 | 恒出 | `{bytes} B`（不做 KiB / MB 换算，不引格式化工具） |
| 形状徽章 | 每个 `categories` 条目 | `{形状} {条数}`（顺序取 DTO 的字典序插入序） |

---

## 路由 / API 设计 (Route / API Design)

本变更**零新增 IPC / 端点 / 参数 / 鉴权**。下表登记新分段的两份数据来源，用于 review 时核对「零新 invoke」：

| 项 | 说明 | 输入 | 输出 | auth |
|---|---|---|---|---|
| `archi_module`（既有） | 右栏 `useArchiModule` 已在调；新分段只多消费 `detail.assets.interface` / `loading` / `error` | `root` + `element`（逐字不变） | `ArchiModuleDetail`（逐字不变） | 本地 IPC |
| 父级 `ArchiGraph.relations`（既有） | `ArchitectureDashboard` 已取，经 `inspector.relations` 传入；新分段只读 | — | `ArchiRelation[]`（逐字不变） | — |
| 新增命令 / 端点 | **无**：组件内零 `commands.*`；`api-panel.tsx` 只从生成绑定 import 类型（`ArchiInterfaceAsset` / `ArchiRelation`），`surface-usage.ts` 同样只 import 类型——两者都不 import `commands` | — | — | — |

---

## 依赖 (Dependencies)

### 运行时依赖

- **零新增 npm 依赖**：`api-panel.tsx` 只用既有 React、`lucide-react`（`ChevronRightIcon`）与 `@/components/ui` 原语（`Badge` / `Button` / `Collapsible` / `ScrollArea`）；`surface-usage.ts` 只用 `@/types/generated/bindings` 的类型。零 `@xyflow/react`、零新状态库。
- **零后端依赖**：不新增 crate、不动 `Cargo.toml`。

### 构建 / 测试依赖

- **零新增 dev-dependency**：测试沿用既有 `@testing-library/react` + `vite-plus/test` 与 `invoke` mock 装置；`api-panel.test.tsx` 可直接以 props 挂载组件（无需图 / 漂移装置）。
- **不跑生成步骤**：`bindings:export`（零 DTO）与 `archi_generate`（零接口定义变化）都 MUST NOT 执行——两者都会把「零 diff」变成「需要 review 的 diff」。
- **编译闭合由桌面端静态检查承接**（`pnpm check`：`vp check` + `knip`），本清单不以命令输出作勾选依据。

---

## 决策留痕

- **D-1 · 反查单点在 `lib/surface-usage.ts`，组件零 filter**：角标与模块清单必须是**同一次派生**——两处各写一份过滤，计数与清单迟早漂移（R5）。组件内因此不出现对 `relations` 的任何 `filter`，只 `usage.apis.get(name)` 查表。
- **D-2 · 两张表分离，不走并集**：`ops` 查 `apis`、`types` / `reexports` 查 `types`，同名跨两表不串（spec 的 scenario 钉住「透传键走 `types` 表」）。`SurfaceUsage` 用两个 `Map` 而非 `Map<名字, {apis, types}>`，让每个调用点**显式选表**——并集表会把「透传查哪张」这条判据藏进实现。
- **D-3 · 计数 = 去重后声明者数，且只有一条计数通道**：`n = 清单.length`，不另存 `count` 字段、不数关系条数；同一 `from` 重复写同名只算一次（spec 的「按元素去重」）。
- **D-4 · ③ / ④ 用单一 `if` 合流**：`ArchiInterfaceAsset` 约定 `present === false` ⇒ 三数组皆空、`bytes = 0`，故「三数组皆空」是 ③ 的超集；一个分支同时覆盖两态，从结构上保证「不可解析」与「留白」不会分叉（spec 的 MUST NOT）。判别留给后端 `abstract`，本组件零新字面量。
- **D-5 · 角标与展开入口同体，零依赖行不设入口**：有声明者的名字行整行就是 `Collapsible` 触发器（角标在触发器内，两级折叠期间恒可见）；零声明者是静态行——不渲触发器、不渲 chevron、不展开成空块，文案「无模块声明使用」（spec 的「不写依赖 0」）。
- **D-6 · 组与名字两层缺省折叠，摘要常显**：一个 schema 可能有二三十个操作，首屏只该出「摘要 + 三个计数」（R4）。折叠件沿用元素树同款原语（`Collapsible` + `ChevronRightIcon` rotate + ghost 按钮），零学习成本。
- **D-7 · `bytes` 直接 `${bytes} B`，`path` 为 null 时只出体量**：仓库无现成字节格式化器（R9），本轮不造工具；`path === null` 是 DTO 的合法形态（派生不出路径），不出占位字面量、不隐藏体量。
- **D-8 · 形状徽章顺序取 DTO 插入序**：`categories` 的 DTO 文档已声明字典序且零条目形状不出现；前端再排一次会让「同一分布两处序」，排序单点留在后端。
- **D-9 · 组件零 effect、零 invoke、不需要 `root`**：数据全部经 props 进入（AC-2）；`loading && asset === null` 才早退「读取中」——重取期间不遮挡已落定内容（key 变更时 hook 已把 detail 清空，故二者等价，但判据按 spec 逐字写，未来 hook 行为变化时不误伤）。
- **D-10 · 边界靠入参面而不是靠自觉**：组件拿不到 `api.status`、`apiFindings`、`resolvedEntry`、漂移标记、签名/字段——AC-7 的四条 MUST NOT（越界态不分叉 / 零红字 / 无「入口」组 / 零签名）没有可读的数据来源，写错也无从下手。
- **D-11 · `index.ts` 零导出增量**：`ApiPanel` 被 `architecture-node.tsx` 消费、`surfaceUsage` 被 `api-panel.tsx` 消费 ⇒ 两者都有生产消费者，不触 knip 的「仅测试引用」红线；也正因此**不必**为测试加导出、**不必**进入口。拆分出去做独立元素只会多一个无消费者的元素（R7）。
- **D-12 · 接口定义零写入（接口面留白 / 无可用契约）**：元素公共面仍只有 `ArchitectureView`，其形态（解构的内联对象入参 → `React.JSX.Element`）契约词汇表达不了（元素文档「契约面留白」段）；`ApiPanel` / `surfaceUsage` 不进公共面 ⇒ 无导出可写。proposal §架构写面明写本相位 MUST NOT 写 `.schema.json`。**被否决的备选**：把两个内部件登记进 `.schema.json`——会把「元素内部分段」升格成跨元素承诺，且返回位 `React.JSX.Element` / `Map` 无契约词汇可落。
- **D-13 · 模块文档已在工作树，本相位只复核不重写**：初稿两行 + 整段 + 换面已落盘（`git status` 一个 `M`）；同一段散文在一轮里改两次，第二稿通常只剩结论、丢掉理由。复核清单（C4）只判三项在位 + 零导出名。
- **D-14 · 版本只动 `package.json`**：desktop 源改动一条 patch（`0.7.50` → `0.7.51`）；`tauri.conf.json` 经 `"version": "../package.json"` 跟随、`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动（AGENT.md 纪律）。
- **D-15 · 拓扑与登记零改动**：新面是 `Desktop.Views.Architecture` 的内部分段，无独立公共面；`entry` 保持未声明（不补、不推定）、`relation.apis` / `types` 不回填（proposal 只留预测：后续登记轮回填时 `Desktop.Views.Architecture → Desktop.GeneratedBindings` 这条边的 `types` 会出现 `ArchiInterfaceAsset` / `ArchiRelation` 两个类型名——本相位只记、不做）。

---

## 验收标准回应

| AC | 设计落点 |
|---|---|
| **AC-1 分段换名且内部键不动** | C3（文案改「公共面」、`value="api"` 逐字保留、文档段三页签零改动）；零改动面（文档段 / 关系图段 / `CardHeader`）；测试面在 `architecture-panel.test.tsx` 补一条分段名断言（spec 测试增量持有） |
| **AC-2 零新 invoke** | C2 的 props 面（无 `root`、无 `commands.*`）+ D-9；「路由 / API 设计」表两行既有来源；数据只来自 `useArchiModule` 载荷与 `inspector.relations` |
| **AC-3 三组与计数** | C2 的组表（组序 / 空组缺席 / 标题计数）+ 摘要层（`abstract` + `path` + `bytes` + 形状徽章）+ D-8（形状序取 DTO） |
| **AC-4 入向反查分表且单点** | C1（过滤 `to === fqn`、两表摊平、去重字典序）+ D-1 / D-2 / D-3；组件内零第二份过滤；`$ref` 不是依赖（C1 边界、C2 边界） |
| **AC-5 四层与聚焦语义** | C2 的渲染结构（四层、两层折叠、模块行 `shortName` + `title` 全 FQN + `onFocus`）+ D-5 / D-6；零依赖文案「无模块声明使用」且无展开入口 |
| **AC-6 四态早退** | C2 的四态早退（判序固定）+ D-4（③④ 单一 `if` 合流）+ 数据模型「四态早退矩阵」（testid 三枚 / 错误只落本分段） |
| **AC-7 越界态与范围边界** | D-10（入参面不含 `api.status` / `apiFindings` / `resolvedEntry` / 签名）+ C2 边界；越界态照渲三组，红字归判据面 |
| **AC-8 零外溢** | 零改动面逐行（`architecture-dashboard.tsx` / 六 hook / 三 lib / 两态面板与三视图 / `index.ts`）+ D-11（入口零导出增量） |
| **AC-9 spec 形态** | spec delta 由 propose 相位交付，本设计只读复核（一个能力目录 `desktop-archi-canvas`、MODIFIED ×1 + ADDED ×1、`## Module Contract` 四类表齐备 + 测试增量）；本变更不改 `openspec/specs/**` |
| **AC-10 零后端与版本** | 「禁止修改文件」六条 + 「零改动面」逐行；配置表一条（`0.7.51`）+ D-14；`archi_drift` 落地后读数逐项不变（见文首预测）、`git status` 零命中 `graph/model/**` |
| **AC-11 架构写面** | C4 复核清单（文档三项在位 + 零导出名）+ 契约资产子表（文档修改已在工作树 / 接口定义零写入 / 模型声明零改动）+ D-12 / D-13 / D-15 |

---

## 待决问题 (Open Questions)

- **Q-1（`asset === null` 且非取数中非错误的退化形态）· 本轮按空态同支收口**：调用面不可达（`focused === null` 时整段不渲、`root === null` 由画布早退承接），纯类型兜底：并入 `archi-api-empty` 且渲 `asset?.abstract ?? ''`。若将来出现可达形态（如 hook 改变键守门口径），须由 spec 补一态，不在本轮。
- **Q-2（依赖角标的可读性）· 本轮不做 tooltip / 悬浮清单**：角标只给数字，具体是谁经「点开名字」看模块清单（两级折叠已是 spec 的定稿形态）。若要「悬浮即见声明者」，属后续增量（不新增取数，但交互范式要重新裁定）。
- **Q-3（`bytes` 单位）· 固定 `B`**：载荷只给字节数，仓库无格式化器（R9）；统一 KiB/MB 换算需要新工具与 spec 条，不在本轮。
- **Q-4（透传目标元素 / 「入口」第 4 组 / 空态③④ 真分叉）· 三件都留给后端加厚那一轮**：`Contract.reexports` 的目标 FQN 没进 DTO、`resolvedEntry` 虽在载荷但本轮显式不出组、`abstract` 换枚举位才能真分叉——三者各需一次后端改动与 spec delta，本轮的「只到名字 + 不按状态分叉」是显式接受的范围边界。

---

## 边界

- **不做**：方案 B / C（新增后端详情命令 / 扩 `ArchiModuleDetail` 载荷）；签名 / 参数 / 字段 / 枚举取值；出向 `$ref` 依赖解析；「入口」第 4 组；行内判据红字与漂移标记；透传 → 目标元素；按 `api.status` 分叉；空态③④ 分叉；`bytes` 格式化工具；任何新导出（`index.ts` 零增量）。
- **MUST NOT 触碰**：`packages/desktop/src-tauri/**`（含 `crates/core/archi/**` / `crates/infra/archi/**` / `src/**`）、`packages/desktop/src/types/generated/**`、`packages/desktop/src/components/ui/**`、`packages/desktop/src/components/standard/**`、`packages/desktop/src/views/architecture/{architecture-view.tsx,index.ts,hooks/**,lib/fqn.ts,lib/marks.ts,lib/drift-marks.ts,components/model-info.tsx,components/dashboard/{architecture-dashboard.tsx,relation-info.tsx,element-tree.tsx,file-tree.tsx,contract-panel.tsx},components/graph/**,agent/**}`、`.dev-team/architecture/models/**/*.schema.json`、`.i.rs` / `.i.ts`、`openspec/specs/**`、`src-tauri/Cargo.toml`。
- **本相位禁令**：零 `archi_element` / `archi_relation` / `archi_generate` 调用；零 `.schema.json` 写入（接口面留白，D-12）；零拓扑改动与零登记回填；零模块文档改写（只复核，D-13）。
- **范围内的措辞面**：`api-panel.tsx` 的显示文案（组标题 / 依赖角标 / 「无模块声明使用」/「读取中」）与 `architecture-node.tsx` 的一条 `TabsTrigger` 文案——两处都由 spec 的判据条锚定，MUST NOT 顺手统一到别处。
