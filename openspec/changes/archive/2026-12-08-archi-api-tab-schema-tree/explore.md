# 架构「公共面」页签：schema → 接口/类型清单的渐进展开

workflow_type: requirement

## 0. 起点：占位符在哪

`packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx:118`

```tsx
<TabsList variant="line" className="mb-2">
  <TabsTrigger value="doc">文档</TabsTrigger>
  <TabsTrigger value="api">接口</TabsTrigger>      {/* ← 本次要做的页签（改名「公共面」） */}
  <TabsTrigger value="relations">关系图</TabsTrigger>
</TabsList>
...
<TabsContent value="api">
  <div className="p-5">敬请期待</div>                {/* ← 唯一占位 */}
</TabsContent>
```

契约面文档（openspec/specs/desktop-archi-canvas/spec.md:21 / :305）把该段明文登记为
「本期占位」，所以做这件事 = 改规格 + 补组件 + （大概率）补后端数据面。

## 1. 现在这一屏能拿到什么数据

```
                      useArchiGraph(root)                     useArchiDrift(root)
                             │                                      │
                    ArchiGraph{elements,relations}         ArchiDriftReport{apiFindings,…}
                             │                                      │
        ┌────────────────────┴──────────────┐                       │
        │                                   │                       │
  TreeColumn(左栏)                  ArchitectureDashboard ──────────┘
                                            │
                                     ArchitectureNode（右栏）
                                            │
                       CardHeader: ModelInfo（元素态）/ RelationInfo（关系态）
                                            │
                       CardContent: Tabs 文档 / 接口 / 关系图
                                            │
                                    useArchiModule(root, fqn)   ← 右栏自己调一次
                                            │
                                  ArchiModuleDetail
                                    ├ element / dependsOn / dependedBy / children
                                    ├ api: {status, contractPath, schemaPath, generatedPath}
                                    └ assets:
                                        ├ topology {file,line,out,in}
                                        ├ interface {path,present,bytes,ops[],types[],reexports[],
                                        │            categories{shape:count}, abstract}
                                        └ doc {path,present,bytes,lines,headings[]}
```

关键事实：**`assets.interface` 已经是「解析 schema 得到的接口/类型清单」**——
`dto::interface_asset` 真的读盘、解 JSON、分出
`ops`（`properties` 带 `x-function` 的键）/ `types`（`$defs` 非透传）/ `reexports`（透传）
+ `categories`（`def_shape` 六形分布）。今天前端**一个字都没消费**（`grep assets` 零命中，
只有测试夹具在抄它）。

但它的粒度只有「名字 + 形状计数」：无签名、无字段、无 `$ref` 目标。

## 2. 「外部依赖（relations）」有两种完全不同的读法

```
schema 的跨元素 $ref 方向                    模型 relation 的方向
──────────────────────────                  ─────────────────────
本元素 ──引用──▶ 其他元素                    其他元素 ──声明依赖──▶ 本元素
（我只允许引用直接子元素）                    （relation.apis / relation.types）

例：App.Foo 的 op「load」                    例：relation(App.Foo → App.Bar){apis:["load"]}
  returns ─▶ ./Bar/Bar.schema.json#/$defs/T  表示 App.Foo 的代码用到 App.Bar 的 load

= 「我依赖谁」（出向）                        = 「谁依赖我」（入向）
数据在 schema 里                             数据已经在 graph.relations 里
需要后端解析（前缀→FQN 反查是 core 判据）      前端一行 filter 即可，零 invoke
```

两侧还能对上：父 schema 的 `$defs` 透传项（reexport）本来就有「目标元素 FQN」
（`Contract.reexports: Map<名, 目标 FQN>`），只是 `ArchiInterfaceAsset.reexports` 只出名字，
把目标丢了。

第三个小事实：`interface_asset` 对坏 JSON 是**容忍**的（`present=true`、三数组空、
`abstract` 指向 `archi_api check`），不像 `load_contracts` 那样 `Err` 停摆——页签要不要
沿用这个容忍口径，是设计点之一。

## 3. 三种数据源方案

| 方案 | 做法 | 成本 | 风险 |
|---|---|---|---|
| **A. 纯前端派生** | 只吃 `assets.interface` 名字 + `graph.relations` 反查 | 零后端、零 IPC、当天可完 | 出不了签名/字段/出向依赖；名字之外的细节一律靠 `read_file` 原文（用户自己看 JSON） |
| **B. 新增按需命令** | `archi_api_detail(root, element)`，命令只在切到接口页签时发一次 | 前端 1 hook + 后端 1 DTO + 1 域函数 | 得动 bindings、DTO 出线清单、命令清单（九→十） |
| **C. 扩 `ArchiModuleDetail`** | 把详情塞进 `assets.interface` 或新增 `assets.apiDetail` | 前端零新 hook | **加剧 agent 上下文成本**：`ArchiModuleDetail` 是 `archi_module` 工具的返回值，经 `cap_result` 50KB 收口；`assets.interface` 的定位注释就是「只给键名摘要，不给 content」 |

方案 B 的形状可以完全照抄既有的 `archi_relation`（按需取数 + 行内错误 + 重试 + 零轮询），
是本仓最熟的那条路。方案 C 与 `desktop-archi-agent` 的上下文纪律正面冲突。

## 4. 「逐步展开」的树形草案（**已被 §5/§6 收敛**，保留以记形态光谱）

> 下面这版画的是**完整细节**（签名 / 字段 / enum 取值 / 出向 `$ref`）。用户裁定取
> **入向 + 名字级**，故最终形态见 §6.2——本节保留，用来对照「做深要花什么代价」。所谓
> 代价就是：签名与逐条形态都**不在** `assets.interface` 里（它只有名字 + 聚合计数），
> 要拿必须走后端，即方案 B。

```
［草案版］接口页签
├─ 摘要行   .dev-team/architecture/models/App/Foo.schema.json · 1.2 KB
│           「既有操作也有类型 · 含透传」
│           [操作 3] [类型 5] [透传 2]      ← categories 六形 chip（class 2 / enum 1 / object 2 …）
│
├─ 操作 (3)                                        ▾ 展开
│   ├─ load                          async · 2 参 → Outcome    外链 1
│   │    ├ params: session: Session, path: string
│   │    ├ returns: Outcome
│   │    └ 外部依赖(1)  ▾
│   │         └ App.Bar  ← #/$defs/T  (跨元素 $ref)
│   ├─ save …
│   └─ …
│
├─ 类型 (5)                                        ▾ 展开
│   ├─ Session                       class · 3 方法 / 2 字段     外链 0
│   │    ├ 方法 create / read / close
│   │    ├ 字段 id: string, state: SessionState
│   │    └ 外部依赖(0)  —
│   ├─ SessionState                  enum · 4 取值
│   │    └ idle / running / done / failed   （const 分支的 const 值 + description）
│   ├─ Widget                        object · 引用 App.Child#/$defs/Widget（透传？不，本地引用）
│   └─ …
│
└─ 透传 (2)                                        ▾ 展开
    ├─ AgentInput → App.Child.Agent   （目标元素已在 schema 里，纯展示）
    └─ …
```

每个节点右侧统一一枚「外部依赖 (N)」角标：N>0 可再展开一层，列出模块 FQN（末段短名 +
全名 title），点击可直接 `onFocus(模块)` 跳到该元素——和左栏树 / 契约面板同一条聚焦语义。

## 5. 用户裁定（已定）

| 问题 | 裁定 |
|---|---|
| 「外部依赖」方向 | **B 入向**：模型 `relations` 反查「谁声明使用了这个名字」——零后端改动 |
| 叶子粒度 | **名字 + 依赖模块清单**（不要签名 / 形态徽标 / 行内判据红字） |
| 页签名 | **「公共面」**（不是「接口」）——见 6.0 |
| 文档段文案 | **不动**：`文档 / 接口契约 / 接口代码` 三个文件页签保留原样（用户先用它核对数据） |
| 新组件文件名 | `components/dashboard/api-panel.tsx`（按数据源命名，与 `assets.interface` 咬合） |
| 规格归属 | **就地改** `desktop-archi-canvas`（不新开能力） |
| 落点数量 | **2 个前端文件**（`api-panel.tsx` + `architecture-node.tsx`）——`architecture-dashboard.tsx` 零改动，见 §6.4 |

⇒ 结论：**本次变更零后端**。schema 解析已经在
`dto::interface_asset`（`archi_module` 的载荷）里做完了，接口页签只是「把已解析好的
清单按三层展开呈现 + 对每个名字做一次 relations 反查」。

## 6. 定稿设计（纯前端）

### 6.0 页签名改「公共面」及其涟漪

改名不只是文案：它把页签的语义从「API 接口」抬成「本模块对外暴露的名字集合」——
而这正好是 `ops` + `types` + `reexports` 三张表的并集含义。

**语义是同源的**：规格给 schema 资产的原话就是

> ② 接口 | `<archi_models_dir>/…/<叶段>.schema.json` | JSON Schema | **这条边跨过去时接触面长什么样**
> （`desktop-archi-api/spec.md:16`）

「公共面」= 规格自己的「接触面」措辞，不是新造词。

**顺带解决一处撞车**：改名前同一个 `CardContent` 里有两级都叫「接口」——

```
改名前                              改名后
分段：文档 / 接口 / 关系图            分段：文档 / 公共面 / 关系图
 └ 文档段内文件页签：                  └ 文档段内文件页签：（不动）
    文档 / 接口契约 / 接口代码            文档 / 接口契约 / 接口代码
                 ↑ 两级同名                        ↑ 层级不同名，各自可指
```

**文档段本轮一个字都不动**（用户裁定：先用它核对数据）。所以「接口契约 / 接口代码」两个
文件页签原样保留——改名只是让**上一级**不再与它们同名，不涉及它们的文案。

**涟漪清单**（逐条已核，裁决已定）：

| # | 位置 | 现状 | 裁决 |
|---|---|---|---|
| 1 | `architecture-node.tsx:114` | `<TabsTrigger value="api">接口</TabsTrigger>` | 只改文案 → `公共面`；**`value="api"` 保留**——新文件名就叫 `api-panel.tsx`，内部键与组件名咬合；`value` 不出线、不被任何测试断言，改它只会平白多一处 diff |
| 2 | 测试断言 | `grep 敬请期待 / name: '接口'` **零命中**（`docTabs()` 只扫 `orientation="vertical"` 的 FileViewerBlock，天然排除分段 tab） | 重命名**零 test churn**；但正因无断言兜底 ⇒ **补一条分段名断言**（放在 `architecture-panel.test.tsx`，那里才挂整棵 `ArchitectureNode`），否则标签会静默漂移 |
| 3 | `desktop-archi-canvas/spec.md:21` | 现行条款：「「接口」段为本期占位（「敬请期待」）」 | **就地改**：改为公共面分段契约 + 指向组件 |
| 4 | 同文件 `:305` | `## Module Contract` 现状表：「三段（文档 / 接口 / 关系图）…接口段占位」 | **就地改** |
| 5 | 同文件 `:366` / `:380` | 过去变更的增量记录行 | **不改**——历史增量记录描述当时状态，新变更追加新行 |
| 6 | 后端 `dto.rs` 的 `abstract` 常量 | `INTERFACE_ABSENT = "接口未写（`.schema.json` 不在盘）"` 等六形态 | **接受原样**：它陈述的是「接口资产」而非页签；改写会波及 `INTERFACE_*` 六常量 + dto/golden 测试，收益不抵成本 |
| 7 | 组名 | 原顾虑「接口页签里的接口组」 | 定为 **操作 / 类型 / 透传**（`ops` 的领域词是 `ContractOp`） |
| 8 | 规格归属 | `desktop-archi-canvas` 的「本期占位」句 | **就地改**，不新开能力 |
| 9 | 文档段文件页签 | `文档 / 接口契约 / 接口代码` | **不动**（用户裁定） |

**新发现（可选增量，零后端）**：`resolvedEntry`（入口解析三态：`path` / `absence` / `problem`）
在 DTO 里有、`archi_module` 每次都在返回，但**前端零渲染**（`grep resolvedEntry` 只命中
测试与 hook）。按「公共面 = 跨过这条边时的接触面」的语义，**入口本身就是公共面的一部分**
⇒ 页签可加第 4 组「入口」，成本为零（`detail.resolvedEntry` 同一份载荷已在手）。
本轮裁定是「最小版」，故记为可选增量。

### 6.1 数据（零新 invoke）

```
useArchiModule(root, fqn) ─ 已在右栏调过一次（ArchitectureNodeViews）
        └─ detail.assets.interface
              path / present / bytes / ops[] / types[] / reexports[]
              categories{shape:count}   ← 只做摘要 chip（拿不到逐条形态）
              abstract                  ← 后端已备好的「一句话判读」六形态
                         +
graph.relations（父级已取，props 已在 ArchitectureNode）
        └─ 反查：relations.filter(r => r.to === fqn)
              · op 名匹配 r.apis      （apis = 依赖 API 名清单）
              · 类型/透传名匹配 r.types（types = 依赖类型 / 定义名清单）
```

计数 = 去重后的 `from` 元素数；模块清单 = `from` 列表（短名走 `lib/fqn::shortName(from, fqn)`
相对本元素收窄，`title` 保留全 FQN）。

### 6.2 三层渐进展开（定为入向 + 名字级）

```
公共面                                                        ← 分段（CardContent 内）
├─ 摘要  abstract 一句 · path · bytes · [class 2][enum 1][object 2]…   ← 第 0 层，常显
│
├─ 操作 (3)                                          ▾ 默认展开       ← 第 1 层
│   ├─ load                                    依赖 2               ← 第 2 层行
│   │    └ ▾ (点开)  App.Core · App.Infra                            ← 第 3 层：模块清单
│   └─ save                                    无模块声明使用
│
├─ 类型 (5)
│   └─ Session                                 依赖 1
│        └ App.Core
│
└─ 透传 (2)
    └─ AgentInput                              依赖 1
```

- 组内空 → 整组不渲（或渲一行「—」，容量上更省心）。
- 模块行可点 → `onFocus(moduleFqn)`，与左栏元素树 / 契约面板同一聚焦语义（需把
  `setFocusOverride` 从 `ArchitectureDashboard` 透到 `ArchitectureNodeViews`）。
- 折叠用一个 `Collapsible`（与 `ElementTree` 同款 `ChevronRightIcon` rotate）。

### 6.3 空态矩阵（全部读现成字段，零新文案判据）

| 情形 | 判据 | 呈现 |
|---|---|---|
| 无 root / 无聚焦 | 上游已早退 | 不涉及 |
| schema 不在盘 | `interface.present === false` | 一行 `abstract`（后端常量「接口未写…」） |
| 在盘但不可解析 | `present && ops/types/reexports 皆空 && abstract === 不可解析` | 一行 `abstract` + 建议看 check |
| 在盘但留白 | 同上，`abstract === 留白` | 一行 `abstract` |
| 正常 | 三组至少一组非空 | 树 |

注意：**不按 `api.status` 分叉**——`api = none` 但 schema 在盘是「越界态照报事实」
（`desktop-archi-contract-panel` 既有条款），页签照渲。

### 6.4 改动面：**2 个前端文件**（不是 4 个）

一个关键发现让改动面缩水：`ArchitectureNodeViews` 已经从 `inspector` 里拿到
`relations`，`setFocusOverride` 也已在 props 顶层——**`architecture-dashboard.tsx` 零改动**。

```
ArchitectureDashboard
  ├─ setFocusOverride ──────────────────┐（已在 ArchitectureNodeProps 顶层）
  └─ inspector: { root, mode, focused, relations, findings, … }  ← relations 已在这里
                      │
            ArchitectureNode（透传 {...props}）
                      │
            ArchitectureNodeViews
              解构加一个 relations  ──▶ <ApiPanel asset loading error relations fqn onFocus />
```

| 文件 | 改动 |
|---|---|
| `components/dashboard/api-panel.tsx` | **新增**：纯展示 + 入向反查（`useMemo` 派生，无 effect、无 invoke、不需要 `root`） |
| `components/dashboard/api-panel.test.tsx` | **新增**：见 §6.5 用例清单 |
| `components/dashboard/architecture-node.tsx` | `TabsTrigger value="api"` 文案改 `公共面`（`value` 不动）；`TabsContent value="api"` 的 `敬请期待` 换成 `<ApiPanel …>`；`ArchitectureNodeViews` 解构多取一个 `relations` |
| `components/dashboard/architecture-dashboard.tsx` | **零改动** |
| `components/architecture-panel.test.tsx` | 补一条分段名断言（见 §6.0 #2）——那里才挂整棵 `ArchitectureNode` |
| `openspec/specs/desktop-archi-canvas/spec.md` | `:21` 与 `:305` 就地改；`:366` / `:380` 不动 |
| `packages/desktop/package.json` | `version` +1 patch |

### 6.5 组件契约（可直接落地）

#### props（四态 + 反查输入，全从既有载荷派生）

```ts
export interface ApiPanelProps {
  /** `archi_module` 载荷的 `assets.interface`；未回数为 null */
  asset: ArchiInterfaceAsset | null;
  /** 取数进行中（只喂空态文案，不参与数据派生） */
  loading: boolean;
  /** 取数失败（`useArchiModule` 的行内错误） */
  error: string | null;
  /** 图关系（`inspector.relations`；入向反查的唯一输入） */
  relations: ArchiRelation[];
  /** 本元素 FQN（过滤 `relation.to` 的锚） */
  fqn: string;
  /** 模块行的聚焦回调（与元素树 / 契约面板同一语义） */
  onFocus: (fqn: string) => void;
}
```

**不需要 `root`**：本轮没有 `read_file` 通路（"打开 schema" 由文档段承担，用户裁定先用它核对数据）。

#### 反查纯函数（`lib/surface-usage.ts`，与 `lib/fqn.ts` / `lib/marks.ts` 同级）

```ts
/** 入向反查索引：名字 → 声明使用它的元素 FQN（字典序、去重）。 */
export interface SurfaceUsage {
  apis: Map<string, string[]>;
  types: Map<string, string[]>;
}

/** `relations` 里 `to === fqn` 的声明，按 `apis` / `types` 两张表摊平。零 IO。 */
export function surfaceUsage(relations: ArchiRelation[], fqn: string): SurfaceUsage;
```

- 三张清单查表规则：`ops` → `apis`；`types` **与** `reexports` → `types`（模型侧只有这两张
  字段，透传键在模型里也是「类型 / 定义名」）。
- 抽成纯函数而不是内联 `useMemo` 的理由：边界值得单测（同名跨两张表、同 `from` 重复写、
  空 `relations`），与 `fqn.ts` 同款待遇；且它被组件真实消费，不触 knip 的「仅测试引用」红线。

#### DOM 与 testid

```
<div data-testid="archi-api-panel">                     flex-col gap-2 p-5 overflow-auto h-full
│
├─ 空态早退（四选一，互斥）
│   loading && !asset        → 「读取中…」            data-testid="archi-api-loading"
│   error !== null           → 行内红字               data-testid="archi-api-error"
│   !asset.present           → 一行 asset.abstract     data-testid="archi-api-empty"
│   三组全空                 → 一行 asset.abstract     data-testid="archi-api-empty"
│
├─ <div data-testid="archi-api-summary">             ← 第 0 层，常显
│     asset.abstract                                   （后端六形态常量，原样）
│     <span className="font-mono">{path} · {bytes} B</span>
│     <Badge data-testid="archi-api-shape">{shape} {count}</Badge>…   ← categories 原序（后端 BTreeMap 已字典序）
│
├─ <SurfaceGroup title="操作" names={asset.ops}      data-testid="archi-api-group" data-group="ops" />
├─ <SurfaceGroup title="类型" names={asset.types}    data-testid="archi-api-group" data-group="types" />
└─ <SurfaceGroup title="透传" names={asset.reexports} data-testid="archi-api-group" data-group="reexports" />
                    └─ 空组整组不渲
```

`SurfaceGroup` 内部（一层组 + 一行名字 + 一层依赖）：

```
Collapsible（组，缺省折叠）                          ← 等点击，首屏只出计数
  <CollapsibleTrigger data-testid="archi-api-group-trigger">▸ 操作 (3)</CollapsibleTrigger>
  <CollapsibleContent>
    <Collapsible>（名字行，缺省折叠）
      <CollapsibleTrigger data-testid="archi-api-name" data-name="load">▸ load</CollapsibleTrigger>
      <span>依赖 2</span>   ← 0 个依赖时写「无模块声明使用」（不写「依赖 0」）
      <CollapsibleContent>
        <button data-testid="archi-api-dependency" title={全 FQN} onClick={() => onFocus(m)}>
          {shortName(m, fqn)}                          ← lib/fqn 单点
        </button>…
      </CollapsibleContent>
    </Collapsible>
```

- 折叠件与 `ElementTree` 同款（`Collapsible` + `ChevronRightIcon` rotate + ghost `Button`），
  不引入新交互范式。
- 组缺省折叠的理由：一个 schema 可能有二三十个 op，首屏只该出「摘要 + 三个计数」——
  这正是「从整体到细节」。
- **不按 `api.status` 分叉**：`api = none` 而 schema 在盘是越界态，照报事实（契约面板既有条款）。

#### 用例清单（`api-panel.test.tsx`）

| # | 用例 | 断言 |
|---|---|---|
| 1 | `loading && asset === null` | 渲 `archi-api-loading`，零组 |
| 2 | `error !== null` | 渲 `archi-api-error`，文案原样回显 |
| 3 | `present === false` | 只渲 `archi-api-empty` + `asset.abstract`，三组零 |
| 4 | `present` 但三组全空（留白） | 同上，`abstract` 是留白常量 |
| 5 | 正常 | 摘要含 path / bytes / 每个 category 一枚 Badge；三组计数正确；组缺省折叠（名字零渲） |
| 6 | 点「操作」触发器 | 列出全部 `ops`，序按载荷原序 |
| 7 | 名字行计数 | 依赖 N 与 `relations` 反查一致；N=0 显示「无模块声明使用」 |
| 8 | 点名字 | 展开依赖清单，模块短名 + `title` 为全 FQN |
| 9 | 点模块 | `onFocus` 恰一次、参数为该模块 FQN |
| 10 | `reexports` 命中 `types` 表 | 透传键的依赖计数来自 `relation.types`（不是 `apis`） |
| 11 | 反向证明 | 组件内零 `commands.*` 调用（纯派生） |

另补一条到 `architecture-panel.test.tsx`：

```
expect(screen.getByRole('tab', { name: '公共面' })).toBeTruthy();
```

#### 空态判据的一个坑

「三组全空」与「不可解析」在 DTO 里**同形**（都是三数组空 + `present: true`），唯一区分
手段是 `abstract` 的常量子串。本轮**不新增判据**：两种情况都只渲 `abstract` 一行——它本身
就把读法写清了（「接口文件不可解析（用 `archi_api` 的 `check` 看诊断）」vs「接口面留白」）。
若将来要分叉，须改后端（`abstract` 换成枚举位），不在本轮。

### 6.6 遗留小裁量（实现时定，不必再问）

1. ~~组名~~ ⇒ 定为 **操作 / 类型 / 透传**。
2. 是否纳入「入口」第 4 组（`detail.resolvedEntry`，零后端）——见 §6.0 末。
3. `reexports` 的目标元素本可天然显示（`Contract.reexports` 有目标 FQN），但
   `ArchiInterfaceAsset.reexports` 只出名字 ⇒ 本次只能靠 relations 反查，拿不到目标。
   想要「透传 → 目标模块」就必须动后端（本裁定排除）。
4. `bytes` 的格式化：本轮直接 `${bytes} B`（仓库无现成字节格式化工具，`lib/token.ts`
   是 token / 百分比专用），不新造格式判据。
5. 「被声明使用但不在公共面」的名字（漂移信号）：不渲——那是 `apiFindings` 的活，
   而且用户裁定不要行内判据红字。

### 6.7 用文档段原文核对数据（用户裁定的用途）

用户保留「接口契约」文件页签是为了**对拍**：那段渲的是 `.schema.json` **原文**（`.json`
后缀走 `FileContent` 的 `<pre>` 分支，不是 markdown），而公共面渲的是同一份文件的**解析结果**。
两条通路指向同一个文件 ⇒ 可逐项手核：

| 公共面显示 | 原文里核什么 |
|---|---|
| 操作 (N) | `properties` 下带 `"x-function"` 的键个数（闸 ⑤ 保证形态恰一键二选一，故这个数可机械数） |
| 类型 (M) | `$defs` 键数 − 透传键数（透传 = 含 `$ref` 且其余键 ⊆ 注记集五项） |
| 透传 (K) | `$defs` 里 `"$ref"` 指向 `.schema.json#/$defs/…` 的条目 |
| 摘要 path / bytes | 与页签标题、`archi_module` 的 `bytes` 同源 |
| 依赖 N（名字级） | **原文里核不到**——数据来自 `graph/model/*.toml` 的 `[[relation]]`，不是 schema |

最后一行是对拍时最容易踩的坑：公共面的「依赖」角标读的是模型关系，schema 原文里
**任何 `$ref` 都不等同于「模块依赖声明」**。核对时要看的是模型文件，不是 schema。

## 7. 落点清单（方案 B —— 本轮不采纳，留作后续加厚时用）

- 后端：`crates/core/archi/src/dto.rs` 新 DTO；`crates/core/archi/src/api/…` 新域函数
  （复用 `validate_schema` / `Contract::from_schema` / `reexport_target` / `def_shape`，
  `$ref` 递归收集目前是 `schema.rs::collect_refs` 私有）
- 命令：`src-tauri/src/commands/archi/mod.rs` 加第 N 条薄包装 + `*_inner`
- 绑定：`bindings:export` 重生成 `src/types/generated/*`（禁手改）
- 前端：`hooks/use-archi-api-detail.ts` + `components/dashboard/api-panel.tsx` 替换占位
- 规格：`desktop-archi-canvas` 的「本章占位」句 + 新能力归属（是否单开 `desktop-archi-api-panel`）
- 版本：`packages/desktop/package.json` +1 patch
