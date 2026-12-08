# 任务: archi-api-tab-schema-tree

> 依据 `design.md`（C1–C4 / D-1–D-15）与 `proposal.md` 的验收标准（AC-1–AC-11）。**次序即依赖**：反查纯函数（`lib/surface-usage.ts`）→ 分段组件（`api-panel.tsx`，消费前者）→ 分段容器接线（`architecture-node.tsx`，消费后者）→ 版本 patch → 架构写面复核 → 收口与交接。测试用例的编写由测试相位承接，本清单不含任何测试编写任务；§6 只做零 diff 核对与交接。
> **一条硬次序**：`surface-usage.ts` 必须先于 `api-panel.tsx`（后者 import 前者），`api-panel.tsx` 必须先于 `architecture-node.tsx`（后者 import 前者）；版本 patch 与三处源改动**同批**提交（仓库纪律：每个 desktop 源改动 +1 patch，半态会让版本号与 diff 对不上）。
> **一条接口面硬约束（D-12）**：两个新符号是**元素内部件**——文件级导出、不经 `views/architecture/index.ts` 外露，`.schema.json` 零写入（proposal §架构写面明写本相位 MUST NOT 写）。导出名写宽（例如进入口 / 进 `index.ts`）即违约，回 §1 / §2 收窄。
> **一条可见面硬约束（D-10）**：`api-panel.tsx` 的入参面 MUST NOT 出现 `api.status` / `apiFindings` / `resolvedEntry` / 漂移标记 / 签名与字段——AC-7 的四条范围边界靠「拿不到数据」保证，不靠自觉。

## 0 · 前置核对（零落笔）

- [x] `archi_module Desktop.Views.Architecture` 读四条：`kind = module`、`path = ["./packages/desktop/src/views/architecture/"]`、`resolvedEntry = { path: null, absence: "undeclared" }`（**未声明入口**，不补、不推定）、`api = { status: declared, contractPath: …/Desktop/Views/Architecture.md, schemaPath: …/Architecture.schema.json, generatedPath: null }`；记录 `fileHash`（写面无调用，只作对照）
- [x] `archi_drift`（summary）与 design 头注对拍：54 元素 / 142 关系、`byGate = { off: 54 }`、`structuralErrors = []`、`errors = 0`、`warnings = 27`、`suppressed = 1`、`apiFindings.total = 94`（`apiEntryMissing 29` / `apiUndeclared 9` / `docMissing 29` / `schemaMissing 27`）、`modelHash = sha256:6ed97b4e…652a4662`、`scan = { 441 / 48 / 2 / 9 }`
- [x] `archi_api check` 读数记录：`mismatched = []` / `orphaned = []` / `missing = []`
- [x] 确认模块文档初稿已在工作树：`git diff .dev-team/architecture/models/Desktop/Views/Architecture.md` 恰含四件事（部件地图两行 / 旧「接口 tab 是显式留白」换面为指路 / `## 公共面分段` 整段 / 不变量「派生单点」补一句）
- [x] 记录版本基线：`packages/desktop/package.json` = `0.7.50`；`src-tauri/tauri.conf.json` 的 `"version": "../package.json"`；`src-tauri/Cargo.toml` 的 `version = "0.1.0"`（收口对照）
- [x] 记录导出面基线：`packages/desktop/src/views/architecture/index.ts` 恰一行 `export { ArchitectureView } from './architecture-view';`（AC-8 的判据本体）
- [x] 记录基线测试读数：`reports/baseline/summary.json` = 11849 pass / 0 fail（本清单不以命令输出作勾选依据）
- [x] 记录 `git status` 起点：`M .dev-team/architecture/models/Desktop/Views/Architecture.md` + 未跟踪的本 change 目录

## 1 · 入向反查单点（C1 · 新增 `lib/surface-usage.ts`）

- [x] 建文件 `packages/desktop/src/views/architecture/lib/surface-usage.ts`，模块头 doc 写清四条边界：入向（`to === fqn`）/ 零 IO / 零命令 / 确定性（声明者字典序）
- [x] `export interface SurfaceUsage { apis: Map<string, string[]>; types: Map<string, string[]> }`：两字段带 doc（「操作名 → 声明者 FQN」/「类型 / 定义名 → 声明者 FQN」，均去重、字典序）；**零 React、零 UI 原语、零 `commands`**（只 `import type { ArchiRelation } from '@/types/generated/bindings'`）
- [x] `export function surfaceUsage(relations: ArchiRelation[], fqn: string): SurfaceUsage`：过滤 `relation.to === fqn` 的声明；按 `relation.apis` → `apis` 表、`relation.types` → `types` 表摊平；同一 `from` 重复写同名只记一次（`Set` 去重）
- [x] 两表的值数组按 `localeCompare` 字典序（沿 `element-tree.tsx` / `contract-panel.tsx` 的既有排序口径）；键序取首次出现序（组件不依赖，无需稳定化）
- [x] 自查反例四条：① 同名跨两表不串（某关系的 `apis` 与 `types` 都含 `X` ⇒ `apis.get('X')` 与 `types.get('X')` 各自命中该声明者，但互不进入对方表）；② 同 `from` 重复写同名只一条；③ `to` 零命中 ⇒ 两张空表（组件经 `?? []` 落「无模块声明使用」）；④ **MUST NOT** 读 schema 的 `$ref` / 不 import 任何解析器
- [x] 自查导出面：文件内只有 `surfaceUsage` / `SurfaceUsage` 两个导出；不新增其他导出、不进 `index.ts`

## 2 · 公共面分段组件（C2 · 新增 `components/dashboard/api-panel.tsx`）

- [x] 建文件 `packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx`，`export interface ApiPanelProps`（六字段：`asset: ArchiInterfaceAsset | null` / `loading: boolean` / `error: string | null` / `relations: ArchiRelation[]` / `fqn: string` / `onFocus: (fqn: string) => void`，逐字段带 doc）与 `export function ApiPanel({ … }: ApiPanelProps): React.JSX.Element`
- [x] 派生唯一入口：`const usage = useMemo(() => surfaceUsage(relations, fqn), [relations, fqn])`；组件内**零第二份 `relations.filter`**（R5）
- [x] 根：`ScrollArea className="h-full" data-testid="archi-api-panel"`，内容区 `flex flex-col gap-2 p-5`；四态都在根内渲染
- [x] 四态早退，判序固定（判据全读 props）：
  - [x] `loading && asset === null` ⇒ 一行 `读取中`（`data-testid="archi-api-loading"`）
  - [x] `error !== null` ⇒ 行内错误原文（`data-testid="archi-api-error"`，`break-all` + 失败色，沿 `architecture-panel.tsx` 失败块同款；不波及画布与左栏）
  - [x] **单一空态判据**：`asset === null` 或 `ops ∪ types ∪ reexports 皆空` ⇒ 一行 `asset?.abstract ?? ''`（`data-testid="archi-api-empty"`）——**一个 `if` 同时覆盖「不在盘」与「三组全空」**，MUST NOT 为其中一态加图标 / 按钮 / 建议清单 / 新字面量（D-4）
- [x] 第 0 层摘要（常显，`data-testid="archi-api-summary"`）：`asset.abstract` 一句；`asset.path !== null` 时渲 `path`（`break-all`）+ `·`，随后恒渲 `{asset.bytes} B`；`Object.entries(asset.categories)` 逐形状一枚 `Badge variant="secondary"`（`data-testid="archi-api-shape"`，文案 `{形状} {条数}`，**不二次排序**，D-8）
- [x] 第 1 层三组（`data-testid="archi-api-group"` + `data-group="ops" | "types" | "reexports"`，`Collapsible` 缺省折叠）：组序恒为 操作 → 类型 → 透传；空组整组不渲（不渲「0 个」、不补占位行）；触发器沿用元素树同款 `CollapsibleTrigger render` → `Button variant="ghost" size="sm"` + `ChevronRightIcon` rotate，`data-testid="archi-api-group-trigger"`，文案 `{组名} ({n})`
- [x] 第 2 层名字行（`data-testid="archi-api-name"` + `data-name`，按载荷原序）：有声明者 ⇒ 整行是名字级 `Collapsible` 触发器，行内右挂 `Badge variant="secondary"` 文案 `依赖 {n}`（`n = usage.<表>.get(name)?.length ?? 0`）；零声明者 ⇒ 静态行（无触发器 / 无 chevron / 无展开入口），同位置 muted 文本 `无模块声明使用`（**MUST NOT** 写「依赖 0」）
- [x] 第 3 层模块清单（`CollapsibleContent`，点开才渲）：逐条 `Button variant="ghost" size="sm"`（`data-testid="archi-api-dependency"`），文本 `shortName(声明者FQN, fqn)`、`title={声明者FQN}`、`onClick={() => onFocus(声明者FQN)}`
- [x] 查表逐组落地：`ops` → `usage.apis`；`types` → `usage.types`；`reexports` → `usage.types`（透传键在模型侧也只能声明成「类型 / 定义名」，spec scenario 钉住）
- [x] 自查入参面与副作用：零 `useEffect`、零 `commands.*`、零 `setInterval`、零 `root` 入参；不 import `apiFindings` / `resolvedEntry` / `api.status` / 漂移标记 / 签名或字段的任何来源（D-10）
- [x] 自查 testid 全清单（spec 逐字）：`archi-api-panel` / `archi-api-summary` / `archi-api-shape` / `archi-api-group`（带 `data-group` 三值）/ `archi-api-group-trigger` / `archi-api-name`（带 `data-name`）/ `archi-api-dependency` / `archi-api-loading` / `archi-api-error` / `archi-api-empty`；MUST NOT 以样式类名作查询挂钩
- [x] 自查导出面：文件内只有 `ApiPanel` / `ApiPanelProps` 两个导出；不进 `index.ts`

## 3 · 分段容器接线（C3 · `architecture-node.tsx`）

- [x] 新增 `import { ApiPanel } from './api-panel';`（与既有 `./relation-info` / `./use-archi-relation` 同组）
- [x] `:95` 的 `inspector: { root, focused }` → `inspector: { root, focused, relations }`（`relations` 已在 `InspectorInputs` 内，`architecture-dashboard.tsx` 零改动）
- [x] `:114` 的 `<TabsTrigger value="api">接口</TabsTrigger>` → 文案 `公共面`；`value="api"` **逐字保留**（不出线、不被断言消费）
- [x] `:118`–`:120` 的 `<TabsContent value="api"><div className="p-5">敬请期待</div></TabsContent>` → `<TabsContent value="api">{focused !== null && <ApiPanel asset={module.detail?.assets.interface ?? null} loading={module.loading} error={module.error} relations={relations} fqn={focused.fqn} onFocus={setFocusOverride} />}</TabsContent>`
- [x] 自查 diff 恰四处（导入 / 解构 / trigger 文案 / content 换组件）：`Tabs` 与 `TabsList` 声明序、`TabsTrigger value="doc"` / `value="relations"`、文档段三页签与 `FileViewerBlock` 调用面、`NodeRelationGraph` 入参、`CardHeader` 两态、`ArchitectureNode` 外层与 `data-testid="archi-canvas"` 全部逐字不变
- [x] 自查文档段三页签文案（`文档` / `接口契约` / `接口代码`）在源码里出现的位置与数量与改动前逐字一致（AC-1 的 MUST NOT 随动）

## 4 · 版本（配置表 · `packages/desktop/package.json`）

- [x] `version`：`0.7.50` → `0.7.51`（唯一改动；零新增配置键）
- [x] 确认 `src-tauri/tauri.conf.json` 仍为 `"version": "../package.json"`（跟随，不手改数值）、`src-tauri/Cargo.toml` 的 `version = "0.1.0"` 逐字不变

## 5 · 架构写面复核（AC-11 · 零写）

- [x] 模块文档三项在位：部件地图两行（`components/dashboard/api-panel.tsx` / `lib/surface-usage.ts`）、`## 公共面分段` 整段（三张表并集 / 入向反查与 `$ref` 的区分 / 四层与折叠缺省 / 四态与不按 `api.status` 分叉 / 范围边界 / 模块行即聚焦入口）、旧「接口 tab 是显式留白」已换为指路且全文无「敬请期待」
- [x] 模块文档**零导出名 / 零签名**：不出现 `ApiPanel` / `surfaceUsage` / `SurfaceUsage` / `ApiPanelProps`（`api-panel.tsx` / `surface-usage.ts` 是文件名，允许）；本相位**零改写**
- [x] 拓扑 / 登记零改动：零 `archi_element` / `archi_relation` 调用；`archi_drift` 复读仍 54 元素 / 142 关系 / `structuralErrors = []`；`entry` 保持未声明、`relation.apis` / `types` 未回填
- [x] `.schema.json` 零写入：`git status --porcelain` 零命中 `models/**/*.schema.json`；`Desktop.Views.Architecture.schema.json` 的 `$defs {}` + `properties {}` 逐字不变——依据是「零导出面变化、接口面留白」，**MUST NOT** 在文档或注释里把它写成「待补接口」
- [x] 零 `archi_generate` 调用：全部 `.i.*` 内容哈希与 §0 基线逐字相等（本元素 `generatedPath = null`、接口面留白 ⇒ 即使调用也零产出；仍 MUST NOT 调用）
- [x] `archi_drift` 落地后读数核对：`errors = 0` / `warnings = 27` / `suppressed = 1` / `apiFindings.total = 94` 逐字不变，且 `Desktop.Views.Architecture` 那条 `undeclaredDependency` 的 occurrence 集与 §0 基线逐字相等（新文件新增的 import 都落在既有边上；出现新条目即说明引了未声明依赖，回 §1 / §2 修 import）
- [x] `archi_api check` 复读：`mismatched` / `orphaned` / `missing` 三列与 §0 基线相等（本变更零接口面改动、零生成物改动）

## 6 · 收口与交接（AC-8 / AC-10）

- [x] `git status --porcelain` 逐行销账：应恰为 `packages/desktop/src/views/architecture/lib/surface-usage.ts`（新）、`packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx`（新）、`packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx`、`packages/desktop/package.json`、`.dev-team/architecture/models/Desktop/Views/Architecture.md`（§0 已在工作树）+ 测试相位新增 / 修改的三个测试文件（若该相位已执行：`api-panel.test.tsx` / `surface-usage.test.ts` 新增、`architecture-panel.test.tsx` 修改）+ 本 change 目录（销账面外）；表外文件按 spec delta 逐条对照——delta 要求改的补登，未要求的判误改
- [x] 零 diff 核对（AC-8 / AC-10 / design「禁止修改文件」六条 + 「零改动面」逐行）：`src-tauri/**`（含 `crates/core/archi/**` / `crates/infra/archi/**` / `src/**`）、`src/types/generated/**`、`src/components/ui/**`、`src/components/standard/**`、`views/architecture/{architecture-view.tsx,index.ts,hooks/**,lib/fqn.ts,lib/marks.ts,lib/drift-marks.ts,components/model-info.tsx,components/dashboard/{architecture-dashboard.tsx,relation-info.tsx,element-tree.tsx,file-tree.tsx,contract-panel.tsx},components/graph/**,agent/**}`、`.dev-team/architecture/graph/model/*.toml`、`.i.rs` / `.i.ts`、`openspec/specs/**`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`
- [x] 零新 invoke 复核（AC-2）：`api-panel.tsx` / `surface-usage.ts` 源码零 `commands.` / 零 `invoke(`；`architecture-node.tsx` 的 diff 里零新增取数调用
- [x] 入口导出面复核（AC-8）：`index.ts` 逐字不变（仍只导出 `ArchitectureView`）；`grep` 全仓无 `from './api-panel'` / `from './surface-usage'` 之外的入口引用
- [x] spec delta 形态复核（只读，不改）：一个能力目录 `desktop-archi-canvas`、`## MODIFIED Requirements` ×1（9 scenario）+ `## ADDED Requirements` ×1（10 scenario）、`## Module Contract` 四类表齐备 + 测试增量；`openspec/specs/**` 零改动
- [x] 交接测试相位（用例内容不在本清单）：`components/dashboard/api-panel.test.tsx`（新：早退四态 / 摘要路径与字节 / 形状徽章 / 三组计数与缺省折叠 / 载荷原序 / 角标与反查一致 / 零依赖文案 / 模块清单短名与全 FQN title / `onFocus` 恰一次 / 透传走 `types` 表 / 零 `commands.*`）、`lib/surface-usage.test.ts`（新：零 relations / `to` 零命中 / 同 `from` 重复写 / 同名跨两表 / 去重与字典序）、`components/architecture-panel.test.tsx`（改：分段名断言 `公共面` 命中、`接口` 零命中、`value="api"` 未变；既有文档段三页签与关系图段用例原样复跑）——断言面以 `specs/desktop-archi-canvas/spec.md` 的「测试增量」表为准
- [x] 静态条件交接：新增两文件只含既有依赖（React / lucide-react / `@/components/ui` / 生成绑定类型 / 本元素内部件），零新包；`pnpm check`（`vp check` + `knip`）由桌面端静态检查承接，本清单不以命令输出作勾选依据；knip 若把 `ApiPanel` / `surfaceUsage` 判成「仅测试引用」，说明 §3 的生产消费没接上，回 §3 修
