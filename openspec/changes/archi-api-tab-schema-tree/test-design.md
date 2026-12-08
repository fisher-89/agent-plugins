# 测试设计: archi-api-tab-schema-tree

> **输入**: 本目录 `proposal.md`（AC-1–AC-11 + 「变更范围」四表 + 「不含」七条收口）、`design.md`（C1–C4、D-1–D-15、一个 `### 模块 Desktop.Views.Architecture` 分组 + `### 无归属` 段 + 「零改动面」+ Q-1–Q-4）、`specs/desktop-archi-canvas/spec.md`（MODIFIED ×1 + ADDED ×1 + 「Module Contract」四类表 + 「测试增量」三行）、`tasks.md`（落笔次序与 §6 测试相位交接）、`reports/test/packages_desktop_vite-plus/{report,results}.json`（本轮回溯的 24 例失败明细：摘要层夹具缺省口径 7 例 + 三套既有挂载点套件 `archi_module` 夹具缺必填 `assets` 17 例）、`reports/test/exec-outputs/` 末号日志与 `reports/test/packages_desktop_vite-plus/mutation/`（突变 dry-run 的 1 例红：`views/architecture/index.ts` 的全文等值撞上沙箱插桩头部 `// @ts-nocheck`）。
> **范围**: 只设计单元测试范围、测试面与断言口径；不写测试命令细节。`vp test` / `pnpm check` / `knip` / `git status` / `archi_drift` 复跑等机械步骤由桌面端静态检查与执行门禁承接，本文不复制命令串。
> **性质**: **纯前端呈现轮**。净新增 2 个源文件（`lib/surface-usage.ts` 入向反查单点 / `components/dashboard/api-panel.tsx` 公共面分段组件）+ 1 个改动源文件（`architecture-node.tsx` 三处接线）+ 版本 patch。零后端、零 DTO、零命令、零绑定、零生成物、零拓扑、零登记、零接口定义写入。
> **测试框架与测区（实测）**: 前端测试为 `vite-plus/test`（`describe` / `expect` / `it` / `vi` 从 `vite-plus/test` 导入，断言即 `expect`，无独立断言库），DOM 渲染走 `@testing-library/react`（jsdom），运行器 `vp test --sequence.shuffle`（`packages/desktop/package.json` 的 `client:test`）；测试文件与源同目录、扩展名 `<主干>.test.ts` / `<主干>.test.tsx`。既有四种形态可沿：① 纯函数侧 `lib/fqn.test.ts`（零渲染、零 IPC、边界逐例给值 + 独立镜像实现对拍）；② 组件侧 `components/dashboard/contract-panel.test.tsx` / `element-tree.test.tsx`（按 props 挂载、只用 `data-testid` / `data-*` 作查询锚、夹具构造器直出）；③ 面板级 `components/architecture-panel.test.tsx`（`vi.mock('@tauri-apps/api/core')` 按命令名分发 `invoke`、`callsOf(command)` 取调用计数、源码自证 `readFileSync(resolve(process.cwd(), 'src/…'))`——源码自证的**读法**另受下条「插桩容忍纪律」约束，读盘不等于可全文等值）；④ **整页挂载级** `views/architecture/architecture-view.test.tsx` / `src/app.test.tsx` / `views/changes/change-detail-view.test.tsx`（渲染整页或路由树、同款按命令名分发的 `invoke` mock；其 `archi_module` 应答须是 `ArchiModuleDetail` 的**十字段全文**——本轮回溯的 17 例正因该应答只有七字段、缺必填 `assets` 而整树卸载）。
> **契约资产核对（`design.md` 变更清单三类）**: ① 模块文档 `.dev-team/architecture/models/Desktop/Views/Architecture.md` —— **在盘**（238 行 / 21014 字节，`assets.doc.headings` 已含「公共面分段」），本相位只读复核、零改写（D-13）。② 接口定义 `.dev-team/architecture/models/Desktop/Views/Architecture.schema.json` —— **在盘但留白**（436 字节，`$defs {}` + `properties {}`，`assets.interface.abstract = 「接口面留白（schema 在盘且无 op / 无类型）」`），本轮**零写入**是判定结论（D-12）而非资产缺失 —— 契约缺口见 `## 不可测试项 2`。③ 模型声明 `.dev-team/architecture/graph/model/*.toml` —— 在盘，54 元素 / 142 关系，零改动。
> **一致性核对（契约面 ⇄ `design.md`）**: `archi_module Desktop.Views.Architecture` 实测 `kind = module`、`path = ./packages/desktop/src/views/architecture/`、`api.status = declared`、`resolvedEntry = { path: null, absence: "undeclared" }`（**未声明入口**）。有效契约为**无**（零 op、零具名类型）⇒ 不能按「design 有 / 契约无」双向核对取数，测试面退回 `design.md` 的「公共函数 / API」（`surfaceUsage` / `ApiPanel`）与「类型定义」（`SurfaceUsage` / `ApiPanelProps`）两张表共 4 条。两侧点名：design 侧 4 条、契约侧 0 条；design 与 tasks 均明写两条新符号是**元素内部件**（不经 `index.ts` 外露）⇒ 缺口性质是「判定为内部件」而非漏登记，逐条记在 `## 不可测试项 2`。
> **粒度判定（两个正交判据：入口定单元 / 契约面与设计面定测什么）**:

| `design.md` 分组 | 入口读数 | 契约面 / 设计面 | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Desktop.Views.Architecture`（`kind = module`、`修改意图 = 新增行为`） | `resolvedEntry = { path: null, absence: "undeclared", problem: "未声明 `entry`（设计阶段）…" }` ⇒ **未声明入口** | 有效契约**无**（`$defs {}` + `properties {}`）⇒ 测试面取 `design.md` 的公共 API 表（`surfaceUsage` / `ApiPanel` / `SurfaceUsage` / `ApiPanelProps`）+ 文件公开导出 | **文件级（被迫降级）**：三章（本模块源文件）+ 三章（既有挂载点套件的回归适配）；**零模块级章节** | 按文件约定（源同目录同主干）：`lib/surface-usage.test.ts`（新）、`components/dashboard/api-panel.test.tsx`（新）、`components/architecture-panel.test.tsx`（既有，改）、`architecture-view.test.tsx`（既有，夹具补） |
| `### 无归属`：`packages/desktop/package.json` | — | 无 | 无测试单元（版本行） | —（见 `## 不可测试项 5`） |
| 既有测试文件（**回归适配**，非新测试面）：`architecture-view.test.tsx` | `Desktop.Views.Architecture` 的 `path` 内、**未声明入口** | 无新契约面；本次仅补 `archi_module` 夹具（断言零变更） | 文件级（既有） | `.../architecture/architecture-view.test.tsx` |
| 既有测试文件（**回归适配**）：`app.test.tsx` | `Desktop`（`path = ./packages/desktop/src/`）、未声明入口 | 同上 | 文件级（既有） | `src/app.test.tsx` |
| 既有测试文件（**回归适配**）：`change-detail-view.test.tsx` | `Desktop.Views.Changes`（`path = ./packages/desktop/src/views/changes/`）、未声明入口 | 同上 | 文件级（既有） | `.../changes/change-detail-view.test.tsx` |
| 契约资产（`Architecture.md` / `.schema.json` / `model/*.toml`） | — | 无 | 无测试单元（写面读数） | —（见 `## 不可测试项 3` / `6`） |

> **降级说明（合法状态，不是终态）**: 入口未声明 ⇒ 本模块本次**零模块级章节**，三处源文件各建一个文件级章节，另有三套既有挂载点套件（`architecture-view` / `app` / `change-detail-view`）的回归适配各一章；`index.ts` 是元素目录的导出面事实，**不是**模型 `entry`，MUST NOT 据此推定模块级单元。建议补入口记在 `## 不可测试项 1`（本相位 MUST NOT 自行补模型声明）。本变更不属 test-only 补测（公开面有新增行为）⇒ 「无测试变更」不适用。
> **范围越界面（回归适配的收录理由）**: 本变更的 `### 涉及模块` 只有 `Desktop.Views.Architecture`，但三套既有整页套件也被本变更的**单点接线**打红——`architecture-node.tsx` 新消费 `module.detail?.assets.interface`，而三套件的 `archi_module` mock 只给七字段、缺必填 `assets`，渲染期 `TypeError` 使整树卸载（`reports/test/.../report.json` 的 17 例 `body` 空 `<div />`）。三者恰是 spec MODIFIED「单一画布组件与两处挂载点」的既有 scenario 的观察面：`architecture-view.test.tsx`（挂载点 A 组件面，且文件在涉及模块 `path` 内）、`app.test.tsx`（挂载点 A 的路由入口，属 `Desktop`）、`change-detail-view.test.tsx`（挂载点 B，属 `Desktop.Views.Changes`）。收录口径：**只补夹具、零新断言**（断言行逐条保持不变、记 `回归`；仅夹具适配行记 `修改`），不把这套件扩成新测试面；`archi_module` 应答按 `ArchiModuleDetail` 标注类型，防同类漂移再次复发。
> **用例条件来源**: 行为 / 场景 / 异常 / 边界取 `design.md`（C1 / C2 / C3、D-1–D-10、Q-1 / Q-4）与 `specs/desktop-archi-canvas/spec.md` 的 ADDED requirement 十道 scenario、MODIFIED 段追加 scenario 与「测试增量」三行；接口定义零条目，不承担任何行为来源。`design.md` 的 `.schema.json` 留白与 proposal AC-7 / AC-11 是一致结论，故不按「验收标准要求接口协议」处置。
> **取数面边界**: 只到接口定义（空）、`design.md` 的公共 API 两表与该模块源公开导出。生成物（`.i.*`）与任何生成物读数 **MUST NOT** 进入本相位取数面；`.schema.json` 零写入是写面读数（`## 不可测试项 2` 后段），不是资产缺位。
> **夹具口径（本轮回溯修订，三档）**:
> - **`api-panel.test.tsx`：正常态基座 + 叠加覆写**。`asset(overrides)` 缺省即**正常态**——`present: true`、`path` 非空、`bytes` 非零、`ops: ['load']`、`types: ['Session']`、`reexports: ['AgentInput']`（三组非空 ⇒ 按契约走四层，不落空态）、`categories` 非空、`abstract` 一句判读。`overrides` 是**逐字段叠加**（基座铺底、只改所写字段），因此摘要层 / 组层 / 名字行 / 模块清单的用例只需覆写所测字段（测 `path === null` 就写 `{ path: null, bytes }`，三组仍在）。需要空态 / 空组 / 零形状的用例 MUST **显式写出三组目标值**：落空态须同时写 `ops: [], types: [], reexports: []`（`present: false` 单独**不足以**落空态——空态判据是「`asset === null` 或三组全空」）；只留一组须把另两组显式写 `[]`。缺省若仍为空，任何单字段覆写都会把正常态用例静默变成空态用例（本轮回溯的 7 例摘要层用例即此形态）。`relation(from, to, { apis, types })` 沿既有 `relation()` 形制补齐两张清单；`onFocus` 用 `vi.fn()`（被测 API 的显式入参）。`surface-usage.test.ts` 零渲染、零 mock，同样用 `relation()` 构造器。
> - **`architecture-panel.test.tsx`：helper 语义不变**。既有 `interfaceOf(overrides)` 的缺省保持**「不在盘」**（`present: false` + 三组空 + `bytes: 0`）——既有用例大量以缺省落空态，本稿不改该 helper 语义；正常态用例 MUST 显式传 `API_ASSET`（`present: true` + 三组各一项 + `categories` 非空）。`detailOf(fqn)` 已是 `ArchiModuleDetail` 十字段全文（含 `assets` 三段），零改动；沿既有 `serveGraphAndDrift` / `callsOf` / `openGraph` / `switchTo` / `docTabs` 助手。
> - **三套既有挂载点套件（`architecture-view.test.tsx` / `app.test.tsx` / `change-detail-view.test.tsx`）：`archi_module` 应答按 `ArchiModuleDetail` 十字段**。新增 `moduleDetailOf(fqn): ArchiModuleDetail` 构造器，**十个字段全给**（`element` / `dependsOn` / `dependedBy` / `children` / `doc` / `api` / `resolvedEntry` / `fileHash` / `assets`（`topology` / `interface` / `doc` 三段）/ `reading`），返回值显式标注 `ArchiModuleDetail`（构造器返回类型或 `satisfies`）——标注是**防漂移手段**：`assets` 是必填字段，缺它时 `architecture-node.tsx` 的 `module.detail?.assets.interface` 在 `ArchitectureNodeViews` 渲染期即求值（JSX children 表达式，不是切到分段才求值）并抛 `TypeError`，React 卸载整树，表现为 `body` 空 `<div />`（17 例即此）。MUST NOT 改源码加 `assets?.` 防御（类型必填，只生出不可测分支），也 MUST NOT 用断言容忍整树卸载。三套件的 `element` 夹具须能在 `ArchiModuleDetail.element` 位上编译（`ArchiElement.api` 为必填）。
> **源码自证的插桩容忍纪律（本轮回溯修订，突变 harness 口径）**: `readFileSync(resolve(process.cwd(), 'src/…'))` 在 Stryker 沙箱里读到的是 `_stryker-tmp/sandbox-*/` 下的**副本**，实测两种形态：① **全部** `.ts` / `.tsx`（含测试文件、`mutate` 面外文件，`src/components/ui/**` 亦然）前置一行 `// @ts-nocheck`；② `mutate` 面内的文件另注入 `stryNS_*` / `stryCov_*` / `stryMutAct_*` 三族 helper，并把表达式改写成 `stryMutAct_xx("n") ? <静态值> : (stryCov_xx("n"), <原表达式>)`——字符串常量、JSX 属性与 JSX 文本子节点**逐字保留**，行数与列宽全变。源码自证因此 MUST 守四条：**① MUST NOT 对原始读盘做全文等值比较**（`trim()` 等值同样不行——副本恒带插桩头部，必红；本轮回溯 Mutation dry-run（`reports/test/exec-outputs/` 末号日志）的唯一红例即 `index.ts` 的 `expect(entry.trim()).toBe(...)`）；**② 首选语义面**（模块命名空间导出键集合、真实渲染产物），对插桩天然中立（先例 `components/agent/index.test.tsx` 的「运行时导出键集合逐字断言」）；**③ 次选字面量面**（`toContain` / `/^export /gm` 计数 / `indexOf` 相对序 / 子串否定），判据 MUST 只依赖插桩不动的字面量（字符串常量、JSX 属性与文本、`import` / `export` 名），MUST NOT 依赖行号、相邻行、空白与缩进；**④ 只在 `mutate` 面外的小文件上**才可「剥掉 `// @ts-nocheck` 首行后做等值」（`index.ts` 属此列——`mutation-stryker-seg-0.conf.json` 的 7 个文件不含它），`mutate` 面内文件不可归一（表达式已被包装），MUST NOT 试图做表达式级清洗。已按本纪律实现的既有自证行（`surface-usage` / `api-panel` 两章的 `toContain` 与计数形态、`architecture-panel` 章 `value="api"` 一行的 `indexOf` 序）无需改写。
> **迭代类型词汇**: `新增`（本变更引入的断言面）/ `修改`（既有断言换面）/ `回归`（断言语义不变的对照与零改动反向锚）。

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 11 条 AC（AC-1…AC-11）；每条都必须在此出现。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|-------|---------|----------------|
| AC-1 | **分段换名且内部键不动**：三段名依次「文档」「公共面」「关系图」；`getByRole('tab', { name: '公共面' })` 命中、`name: '接口'` 零命中；`Tabs` `value` 逐字仍是 `"api"`；文档段三文件页签文案与行为逐字未变 | `packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx` |
| AC-2 | **零新 invoke**：数据全来自右栏既有 `useArchiModule` 载荷与父级既有 `relations`；组件内零 `commands.*`、零 `useEffect`、零间隔器；聚焦切换后调用计数不变（调用计数断言，口径缺口见 `## 不可测试项 4`） | `.../components/dashboard/api-panel.tsx -> .../components/dashboard/api-panel.test.tsx`（零 invoke 计数）；`.../components/dashboard/architecture-node.tsx -> .../components/architecture-panel.test.tsx`（分段切换与交互零新增取数）；**回归**：三套既有挂载点套件的 `archi_graph` / `archi_module` 调用计数断言原样复跑（`.../architecture/architecture-view.test.tsx` / `src/app.test.tsx` / `.../changes/change-detail-view.test.tsx`，夹具补齐见 `## 单元测试` 末三章） |
| AC-3 | **三组与计数**：组序恒为 操作 → 类型 → 透传；空组整组不渲；组标题带计数；摘要层常显（`abstract` + `path` + `bytes` + `categories` 逐形状徽章，形状按 `categories` 序） | `.../components/dashboard/api-panel.tsx -> .../components/dashboard/api-panel.test.tsx` |
| AC-4 | **入向反查分表且单点**：`ops` 名只查 `relation.apis`，`types` 与 `reexports` 名只查 `relation.types`；计数 = 去重后的声明者数；反查只存在于 `lib/surface-usage.ts`（组件零第二份过滤）；零读 `$ref` | `.../lib/surface-usage.ts -> .../lib/surface-usage.test.ts`（分表 / 去重 / 字典序 / 零 `$ref`）；`.../components/dashboard/api-panel.tsx -> .../components/dashboard/api-panel.test.tsx`（三组查表落地 + 单点自证） |
| AC-5 | **四层与聚焦语义**：组与名字行缺省折叠（首屏零名字行）；点名字按载荷原序展开；模块行为相对本元素收窄的短名 + `title` 全 FQN；点模块行恰触发一次聚焦切换；零依赖名字行呈「无模块声明使用」且无展开入口 | `.../components/dashboard/api-panel.tsx -> .../components/dashboard/api-panel.test.tsx`（四层与折叠 / 短名 / `onFocus` 恰一次）；`.../components/dashboard/architecture-node.tsx -> .../components/architecture-panel.test.tsx`（模块行 → 聚焦切换的组合链路） |
| AC-6 | **四态早退**：取数中 / 取数失败 / `present === false` / 三组全空各有 testid（`archi-api-loading` / `archi-api-error` / `archi-api-empty`）；后两态渲染结构完全一致、都只渲 `abstract` 一行；取数失败只落本分段，画布与左栏三视图照常 | `.../components/dashboard/api-panel.tsx -> .../components/dashboard/api-panel.test.tsx`（四态与判序）；`.../components/dashboard/architecture-node.tsx -> .../components/architecture-panel.test.tsx`（四态接线 / 失败只落本分段） |
| AC-7 | **越界态与范围边界**：`api = none` 而 schema 在盘的元素照渲三组；渲染产物零签名 / 参数 / 字段 / 枚举取值、零判据红字、零漂移标记、无「入口」组 | `.../components/dashboard/api-panel.tsx -> .../components/dashboard/api-panel.test.tsx`（入参面与「无第四组」）；`.../components/dashboard/architecture-node.tsx -> .../components/architecture-panel.test.tsx`（`api.status = none` + 接口在盘的越界态） |
| AC-8 | **零外溢**：`architecture-dashboard.tsx` / 六个 fetch hook / `lib/fqn.ts` / `lib/marks.ts` / `lib/drift-marks.ts` / 两态面板 / 关系图段 / 左栏三视图全零 diff；`index.ts` 仍只导出那一支（knip 判红即违约） | `.../components/dashboard/architecture-node.tsx -> .../components/architecture-panel.test.tsx`（零外溢源码自证 + `index.ts` 入口导出面，两行均按插桩容忍纪律取语义面 / 字面量面，零全文等值）；**既有挂载点回归**（仅补 `archi_module` 夹具、断言逐条不变）：`.../architecture/architecture-view.tsx -> .../architecture/architecture-view.test.tsx`（挂载点 A 组件面）、`src/app.tsx -> src/app.test.tsx`（挂载点 A 路由入口）、`.../changes/change-detail-view.tsx -> .../changes/change-detail-view.test.tsx`（挂载点 B）；其余文件的零 diff 为 `git status` 读数（`## 不可测试项 7`） |
| AC-9 | **spec 形态**：delta 恰一个能力目录（`desktop-archi-canvas`），`## MODIFIED Requirements` ×1（8 scenario 保留 + 追加 1 ⇒ 9）与 `## ADDED Requirements` ×1（10 scenario）；每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`；`## Module Contract` 四类表齐备 | —（规格文本形态，见 `## 不可测试项 3`） |
| AC-10 | **零后端与版本**：`git diff --name-only` 零命中 `src-tauri/**`、`src/types/generated/**`、`models/**/*.schema.json`、`.i.*`；`archi_drift` 仍 54 元素 / 142 关系、`structuralErrors` 空；`package.json` `0.7.50 → 0.7.51`、`src-tauri/Cargo.toml` 逐字不变 | —（`git diff` / `archi_drift` / 版本行读数，见 `## 不可测试项 5`） |
| AC-11 | **架构写面**：拓扑与登记零改动（零新增元素 / 零新增关系 / `relation.apis` / `types` 未回填）；模块文档初稿在位且零导出名 / 零签名 | —（写入事实与 `git status` 读数；文档已在盘核对，见 `## 不可测试项 6`） |

> **覆盖方式归处**（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）：
> - **AC-1** → `architecture-node` 章三行（分段名 DOM 断言 / `value="api"` 源码自证 / 文档段三页签回归复跑）。
> - **AC-2** → `api-panel` 章「零取数」一行（全流程 `invoke` 计数为 0）+ `architecture-node` 章「分段切换零取数」与「模块行切聚焦」两行（`archi_graph` / `archi_drift` / `archi_relation` 恒不变，`archi_module` 只按既有 hook 重取新元素）+ 三套既有挂载点套件的既有调用计数断言复跑（`architecture-view` / `app` / `change-detail-view` 三章）。
> - **AC-3** → `api-panel` 章摘要层八行（含 `path === null` / 体量边界 / 形状序 / 超长 path）+ 夹具口径自证一行 + 组层四行（组序 / 计数 / 空组缺席 / 首屏折叠）。
> - **AC-4** → `surface-usage` 章十三行（入向 / 分表 / 去重 / 字典序 / 零命中 / `$ref` 自证）+ `api-panel` 章查表三行（透传走 `types`、透传不串 `apis`、`ops` 不串 `types`）。
> - **AC-5** → `api-panel` 章组折叠两行 + 名字行两行 + 模块清单五行（短名 / `title` / 序 / `onFocus` 恰一次）+ `architecture-node` 章组合链路一行。
> - **AC-6** → `api-panel` 章四态十行（含判序与 ③④ 同形）+ `architecture-node` 章接线四行。
> - **AC-7** → `api-panel` 章三行（越界态照渲 / 无「入口」组 / 入参面自证）+ `architecture-node` 章越界态一行。
> - **AC-8** → `architecture-node` 章源码自证两行（`architecture-node.tsx` 结构面 + `index.ts` 入口导出面——命名空间键集合为主判据、字面量面为辅，MUST NOT 全文等值；两态面板与关系图调用面逐字在位）；三套既有挂载点套件的夹具适配章（`archi-canvas` / `archi-element-tree` / `nav-changes` / `archi-chat-expand` / `detail-tab-flow` 等既有查询锚原位复跑，证明新接线未把整页打空）；零 diff 读数组归 `## 不可测试项 7`。
> - **AC-9 / AC-10 / AC-11** → 无测试单元：规格文本形态、`git` 与 `archi_drift` 读数、架构写面（文档 / 拓扑 / `.schema.json` / 生成物的零写入与零调用）都是文件读数。

---

## 单元测试

### packages/desktop/src/views/architecture/lib/surface-usage.ts -> packages/desktop/src/views/architecture/lib/surface-usage.test.ts

**粒度判定**：`Desktop.Views.Architecture` 的 `resolvedEntry.path = null`（`absence = "undeclared"`）⇒ **文件级（被迫降级）**，`MUST NOT` 出模块级章节；左侧写源文件路径，右侧为源同目录同主干测试文件（既有 `lib/fqn.test.ts` / `lib/marks.test.ts` 同款落点）。建议补入口见 `## 不可测试项 1`。

**测试面**：有效契约无（`$defs {}` + `properties {}`）⇒ 取 `design.md`「公共函数 / API」的 `surfaceUsage` 与「类型定义」的 `SurfaceUsage` 两条，配 C1 的四条边界与 spec「反查 SHALL 单点」「依赖方向恒为入向」两段判据条。零猜测：条目全部来自这两处，无一条来自 `grep` 源文件的导出声明。

**查询锚**：纯函数，断言直接取两表（`usage.apis.get(name)` / `usage.types.has(name)` / `[...usage.apis.keys()].sort()`）；源码自证读真实源文件（`readFileSync(resolve(process.cwd(), 'src/views/architecture/lib/surface-usage.ts'))`，先例 `architecture-panel.test.tsx:2634`）。

#### 待测功能

- `surfaceUsage(relations: ArchiRelation[], fqn: string): SurfaceUsage`: 入向反查单点——过滤 `relation.to === fqn` 的声明，`relation.apis` 摊进 `apis` 表、`relation.types` 摊进 `types` 表；声明者去重 + `localeCompare` 字典序；零 IO、零命令、确定性
- `SurfaceUsage { apis, types }`: 两张「名字 → 声明者 FQN 清单」表（两个独立 `Map`，只登记被声明过的名字，互不串表、互不充抵）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `surfaceUsage` 入向过滤 | 正向 | `App.Core → 本元素` 声明 `apis = ['load']` ⇒ `apis.get('load') === ['App.Core']`；同形关系反向（`本元素 → App.Core`）的 `apis` 不进任何一张表（判据只看 `to`，出向不是依赖） | 新增 |
| `surfaceUsage` 分表摊平 | 正向 | 单条 `App.Core → 本元素` 关系带 `apis = ['load','save']`、`types = ['Session','AgentInput']` ⇒ `apis` 键集 `{load, save}`、`types` 键集 `{Session, AgentInput}`（两清单各进各表，零交叉） | 新增 |
| `surfaceUsage` 同名跨两表不串 | 边界 | 关系 A `apis = ['X']`、`types = ['X']` ⇒ `apis.get('X')` 与 `types.get('X')` 各含 A（两表各自记，不并）；另一关系 B 只在 `apis` 声明 `'load'` ⇒ `types.has('load') === false`（不补空数组、不跨表充抵） | 新增 |
| `surfaceUsage` 声明者去重 | 边界 | 三条关系同 `from → 本元素` 各写同名 ⇒ 清单长度 1；单条关系 `apis = ['load','load']`（同 `from` 重复写）⇒ 仍 1 条（`MUST NOT` 计关系条数） | 新增 |
| `surfaceUsage` 字典序 | 正向 | 声明者输入序 `['App.Zeta','App.Core','App.Infra']` ⇒ 清单 `['App.Core','App.Infra','App.Zeta']`（`MUST NOT` 保输入序）；大小写混排夹具 `['App.b','App.B','App.a']` ⇒ 清单逐字等于该数组按 `localeCompare` 的结果（判据与 `element-tree.tsx` / `contract-panel.tsx` 同一排序口径，用例不自造第三套序） | 新增 |
| `surfaceUsage` 零 relations | 异常 | `relations = []` ⇒ `apis.size === 0 && types.size === 0`（零键、零 panic） | 新增 |
| `surfaceUsage` `to` 零命中 | 异常 | 全部关系的 `to` 为其他元素（含 `from === fqn` 的出向关系）⇒ 两张空表（`MUST NOT` 因同名名字被凑出） | 新增 |
| `surfaceUsage` 自环关系 | 边界 | `from === to === fqn` 的关系带 `apis = ['load']` ⇒ `apis.get('load') === [fqn]`（判据只看 `to`，自环按入向计入，`MUST NOT` 另加排除） | 新增 |
| `surfaceUsage` `fqn` 形态边界 | 边界 | `''` / `'   '` / 超长串（`'X'.repeat(1200)`）/ 含 `\n` / `\0` / emoji / 大小写变体（`'app.auth'` 对 `'App.Auth'`）⇒ 逐字精确匹配、零归一：仅逐字相等的 `to` 命中，空串 fqn 只命中 `to === ''` 的关系，零 panic | 新增 |
| `surfaceUsage` 名字形态边界 | 边界 | `apis = ['']` / `['a\nb']` / `['🚀']` / 超长名（`'A'.repeat(1200)`）⇒ 键逐字保留（不 `trim`、不截断、不丢键、不合并） | 新增 |
| `surfaceUsage` 规模面 | 边界 | 500 条关系（其中 200 条 `to === fqn`）⇒ 每名字清单完整、`MUST NOT` 截断、线性、零 panic | 新增 |
| `surfaceUsage` 纯函数确定性 | 边界 | 同一入参连续两次调用两张表逐字相等（size / 键序 / 值序全等）；等价 relations 仅顺序不同 ⇒ 两表的值清单相等（值序恒字典序，不渗输入序） | 新增 |
| `surfaceUsage` 键集合完整（顺序不作判据） | 边界 | `[...apis.keys()].sort()` 与 `[...types.keys()].sort()` 等于预期名字集合（键序取首次出现序、组件不依赖，`MUST NOT` 把键序写成判据） | 新增 |
| `SurfaceUsage` 两表形态 | 正向 | 返回值两字段都是 `Map`（`instanceof Map`），值一律 `string[]`；某表零声明者时该表存在且为空（`MUST NOT` 返回 `undefined` / `null`，调用方因此可用 `?? []` 落「无模块声明使用」） | 新增 |
| 源码自证（零 IO / 零命令 / 零 `$ref` / 导出面） | 边界 | 真实源全文：零 `invoke(`、零 `commands.`、零 `@tauri-apps`、零 `from 'react'`、零 `@/components/ui`、零 `$ref`（反查不读 schema 内部引用）；`export` 声明恰 2（`surfaceUsage` / `SurfaceUsage`），文件内零其他导出 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（内存 `ArchiRelation[]` 构造器） | 零 mock：`surfaceUsage` 只吃数组与字符串，`relation(from, to, { apis, types })` 构造器直出（沿 `architecture-panel.test.tsx` 的 `relation()` 形制补齐两张清单）；零 fs、零解析、零进程边界 | 全部行为用例（入向 / 分表 / 去重 / 字典序 / 零命中 / 形态与规模边界） |
| 无 mock（真实源文件读取） | `readFileSync(resolve(process.cwd(), 'src/views/architecture/lib/surface-usage.ts'), 'utf8')` 直读真实源，零模块替身（先例 `architecture-panel.test.tsx:2634` 的定时器自证） | 零 IO / 零命令 / 零 `$ref` / 导出面自证 |
| 零 IPC 装置（反向锚） | 本文件不装配 `vi.mock('@tauri-apps/api/core')`：`surface-usage.ts` 只 `import type` 生成绑定的类型（编译期擦除）⇒ 实现若偷调命令，测试会因未 mock 的 `invoke` 与 jsdom 无 Tauri 宿主而直接失败 | 全部用例（纯函数零 IO 的运行时保证） |

### packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx -> packages/desktop/src/views/architecture/components/dashboard/api-panel.test.tsx

**粒度判定**：同属 `Desktop.Views.Architecture`，入口未声明 ⇒ **文件级**；落点按组件约定（源同目录同主干 `api-panel.test.tsx`，与 `contract-panel.test.tsx` / `element-tree.test.tsx` 同款）。本组件是元素内部件（不经 `index.ts` 外露），测试按 props 直挂。

**测试面**：`design.md`「公共函数 / API」的 `ApiPanel` 与「类型定义」的 `ApiPanelProps` 两条（有效契约无），行为条件取 C2 的四态早退/四层渲染/派生、D-5–D-10 与 spec ADDED requirement 的十道 scenario 及 testid 清单。**`SurfaceUsage` 不在此章复测**（其行为归 `surface-usage` 章），本章只判「查表落地与单点消费」。

**查询锚**：只用 spec 逐字给出的 testid —— `archi-api-panel` / `archi-api-summary` / `archi-api-shape` / `archi-api-group`（`data-group`）/ `archi-api-group-trigger` / `archi-api-name`（`data-name`）/ `archi-api-dependency` / `archi-api-loading` / `archi-api-error` / `archi-api-empty`；多组场景先用 `data-group` 定位组再 `within(group)` 取触发器与名字行。`MUST NOT` 以样式类名作查询挂钩。

#### 待测功能

- `ApiPanel({ asset, loading, error, relations, fqn, onFocus }: ApiPanelProps): React.JSX.Element`: 四态早退（判序固定）+ 四层渲染（摘要 → 三组 → 名字行 → 模块清单）+ 入向反查派生（`useMemo(() => surfaceUsage(relations, fqn), [relations, fqn])`，组件内零第二份过滤）；零 effect、零 `commands.*`、零间隔器、不需要 `root`
- `ApiPanelProps`: 六字段入参面（`asset: ArchiInterfaceAsset | null` / `loading: boolean` / `error: string | null` / `relations: ArchiRelation[]` / `fqn: string` / `onFocus: (fqn: string) => void`），且**不含** `api.status` / `apiFindings` / `resolvedEntry` / 漂移标记 / 签名与字段来源

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `ApiPanel` 取数中 | 正向 | `loading: true, asset: null, error: null` ⇒ 仅 `archi-api-loading`（文案「读取中」），零 `archi-api-group` / `archi-api-summary` / `archi-api-empty`；根 `archi-api-panel` 恒在 | 新增 |
| `ApiPanel` 判序①（取数中优先） | 边界 | `loading: true, asset: null, error: 'archi_module 失败'` ⇒ 仍只渲「读取中」，零 `archi-api-error`（判序固定：`loading && asset === null` 先于 `error !== null`） | 新增 |
| `ApiPanel` 重取不遮挡已落定内容 | 边界 | `loading: true` 但 `asset` 非空 ⇒ 走正常四层（判据是 `loading && asset === null`），零 `archi-api-loading`（D-9） | 新增 |
| `ApiPanel` 取数失败 | 异常 | `error: 'archi_module 失败：C:\\x 不存在'`、`asset: null`、`loading: false` ⇒ 仅 `archi-api-error` 且文本逐字含错误原文（`break-all` 失败块），零组、零 `archi-api-loading` / `archi-api-empty` | 新增 |
| `ApiPanel` 判序②（失败优先于空态） | 异常 | `error !== null` 且 `asset` 三数组**显式全空**（`ops: [], types: [], reexports: []`）⇒ 落错误面，零 `archi-api-empty`（失败不静默成「留白」） | 新增 |
| `ApiPanel` schema 不在盘 | 异常 | `asset.present: false` 且**三数组显式全空**（`present: false` 单独不足以落空态）、`bytes: 0`、`path: null`、`abstract` 取后端「接口未写（`.schema.json` 不在盘）」原文 ⇒ 仅 `archi-api-empty`、文本逐字等于 `abstract`；零组、零 `archi-api-shape`、零 `archi-api-name` | 新增 |
| `ApiPanel` 在盘但三组全空（留白） | 边界 | `present: true`、**三数组显式全空**、`abstract: '接口面留白（schema 在盘且无 op / 无类型）'` ⇒ 同一 testid `archi-api-empty`，零组零徽章 | 新增 |
| `ApiPanel` 在盘但三组全空（不可解析） | 边界 | `present: true`、**三数组显式全空**、`abstract: '接口文件不可解析（…）'` ⇒ 与「留白」同结构同 testid，仅文本不同 | 新增 |
| `ApiPanel` ③④ 不分叉 | 边界 | 两态渲染产物对照：`archi-api-empty` 各恰 1 个、两态 `data-testid` 集合相等、组数与徽章数皆为 0、`within(empty)` 零 `role="button"`、零图标 / 建议清单 —— 结构差异为零（D-4，spec 的 MUST NOT 由单一 `if` 保证） | 新增 |
| `ApiPanel` 退化形态（`asset === null` 且非取数中非错误） | 边界 | `asset: null, loading: false, error: null` ⇒ 并入空态：`archi-api-empty` 在场且文本为空串（`asset?.abstract ?? ''`），零组（Q-1：调用面不可达，纯类型兜底） | 新增 |
| `ApiPanel` 摘要层常显 | 正向 | 正常态：`archi-api-summary` 在场且含 `abstract` 全文、`path` 原文、`·` 分隔与 `{bytes} B` | 新增 |
| `ApiPanel` `path === null` | 边界 | 正常态 + `path: null, bytes: 12345` ⇒ 只渲 `12345 B`，文本零 `·`、零占位字面量（D-7：不出 `null` / `—`） | 新增 |
| `ApiPanel` 体量不换算 | 边界 | `bytes: 12345678` ⇒ 文本恰 `12345678 B`，零 `KiB` / `MB` / `kB`（R9：不新造格式化器） | 新增 |
| `ApiPanel` 体量边界 | 边界 | 正常态 `bytes: 0` ⇒ `0 B` 照出（不隐藏）；`bytes` 取 32 位上限 `4294967295` ⇒ 逐字符照出、零科学计数法 | 新增 |
| `ApiPanel` 形状徽章 | 正向 | `categories: { class: 2, enum: 1, object: 2 }` ⇒ 三枚 `archi-api-shape`，文本依次 `class 2` / `enum 1` / `object 2` | 新增 |
| `ApiPanel` 形状序零二次排序 | 边界 | `categories` 插入序为非字典序（`{ variant: 1, class: 2, enum: 3 }`）⇒ 徽章 DOM 序与插入序逐字一致（D-8：排序单点在后端，前端零 `sort`） | 新增 |
| `ApiPanel` 零形状分布 | 边界 | 正常态基座（三组非空）上只覆写 `categories: {}` ⇒ 零 `archi-api-shape`，摘要的 `abstract` / `path` / `bytes` 照渲（不补「无形状」占位） | 新增 |
| `ApiPanel` 超长 path | 边界 | `path` 为 `'models/'.repeat(200)` + 文件名（>1000 字符）⇒ 摘要内逐字完整（零截断、零省略号） | 新增 |
| `ApiPanel` 三组与计数 | 正向 | `ops` 3 / `types` 5 / `reexports` 2 ⇒ 组 `data-group` 序列恰 `['ops','types','reexports']`，标题文本依次 `操作 (3)` / `类型 (5)` / `透传 (2)` | 新增 |
| `ApiPanel` 空组整组不渲 | 边界 | 只留 `ops` 非空（`types` / `reexports` **显式写 `[]`**）⇒ 恰 1 个 `archi-api-group`（`data-group="ops"`）；页内零 `类型 (0)` / `透传 (0)` 文本、零空组占位行 | 新增 |
| `ApiPanel` 缺省折叠（首屏零名字行） | 正向 | 正常态 `ops` 30 项 ⇒ 首屏 `archi-api-name` 计数为 0，组标题 `操作 (30)` 与摘要照出（R4：首屏只出摘要 + 三个计数） | 新增 |
| `ApiPanel` 点开组按载荷原序 | 正向 | 点 `ops` 组触发器 ⇒ `archi-api-name` 恰 n 个（n = `asset.ops.length`）且 `data-name` 序列逐字等于 `asset.ops` 原序；夹具取非字典序 `['save','load','update']`，证明前端零排序（组标题计数仍是 `操作 (3)`） | 新增 |
| `ApiPanel` 两级折叠幂等 | 边界 | 点开组 → 点收 → 再点开 ⇒ `data-name` 序列与首次展开逐字相等（零累积、零重复、零序漂移） | 新增 |
| `ApiPanel` 依赖角标 | 正向 | 某名字有 2 个声明者 ⇒ 组展开后（名字行未展开）该行已可见 `依赖 2`（D-5：角标在触发器内，两级折叠期间恒可见） | 新增 |
| `ApiPanel` 零依赖文案 | 异常 | 某名字 `surfaceUsage` 零命中 ⇒ 该行含 `无模块声明使用`，页内零 `依赖 0` 文本（spec 的 MUST NOT） | 新增 |
| `ApiPanel` 零依赖行无展开入口 | 边界 | 点该零依赖行 ⇒ `archi-api-dependency` 仍为 0、`within(该行)` 零 `role="button"`（静态行，不渲触发器 / chevron，不展开成空块） | 新增 |
| `ApiPanel` 角标与清单同源 | 边界 | 三条声明者其中一条重复写同名 ⇒ 角标 `依赖 3`（去重后声明者数，非关系条数）且点开后 `archi-api-dependency` 恰 3 条 | 新增 |
| `ApiPanel` 点名字展开模块清单 | 正向 | 点名字行 ⇒ `archi-api-dependency` 恰 n 条，文本为 `shortName(声明者, fqn)`、`title` 为全 FQN（`MUST NOT` 只给短名或只给 FQN） | 新增 |
| `ApiPanel` 短名收窄语义 | 边界 | 本元素 `App.Auth`：声明者 `App.Auth.Token` ⇒ 文本 `Token`；声明者 `Other.Svc`（与本元素零公共前缀）⇒ 文本为全 FQN `Other.Svc`（复用 `lib/fqn` 的 `shortName`，MUST NOT 新写收窄算法） | 新增 |
| `ApiPanel` 模块行序 | 边界 | 声明者输入非字典序（`['App.Zeta','App.Core']`）⇒ 模块行按反查清单（字典序）呈现 | 新增 |
| `ApiPanel` 点模块行 | 正向 | 点一条模块行 ⇒ `onFocus` 恰被调用一次（`toHaveBeenCalledTimes(1)`）且入参为该声明者全 FQN | 新增 |
| `ApiPanel` 透传查 `types` 表 | 正向 | `reexports = ['AgentInput']` 且关系以 `types = ['AgentInput']` 声明 ⇒ 透传行 `依赖 1` 且模块清单 1 条 | 新增 |
| `ApiPanel` 透传不串 `apis` 表 | 异常 | `reexports = ['X']` 且关系仅以 `apis = ['X']` 声明 ⇒ 透传行 `无模块声明使用`（spec：透传键查 `types` 表，不是 `apis` 表） | 新增 |
| `ApiPanel` `ops` 不串 `types` 表 | 异常 | `ops = ['load']` 且关系仅以 `types = ['load']` 声明 ⇒ 操作行 `无模块声明使用`（查表规则双向成立） | 新增 |
| `ApiPanel` 零取数 | 边界 | 全流程（四态切换 / 展开组 / 展开名字 / 点模块行）⇒ `invoke` mock 调用计数恒为 0（AC-2：组件零 `commands.*`、零 `useEffect`、零间隔器）；末拍落空态须**三组显式全空**（覆写 `present: false` 不清空三组） | 新增 |
| `ApiPanelProps` 入参面（越界态不可分叉） | 边界 | 以正常 asset 挂载（三组非空）⇒ 三组照渲，页内零「无接口面」文案、不整段隐藏；入参面无 `api` / `findings` / `resolvedEntry` / `entries` 字段（源码自证逐字）：AC-7 的四条 MUST NOT 没有可读数据源（D-10） | 新增 |
| `ApiPanel` 无「入口」第四组 | 边界 | `data-group` 取值集合 ⊆ `{ops, types, reexports}`、组数 ≤ 3、页内零 `入口` 文本（Q-4：`resolvedEntry` 本轮不出组） | 新增 |
| `ApiPanel` 源码自证（零 effect / 零 invoke / 单点派生） | 边界 | 真实源全文：零 `useEffect` / `setInterval` / `setTimeout` / `invoke(` / `commands.`；`surfaceUsage(` 恰一处（`useMemo` 内）、`useMemo(` 恰一处、零 `relations.filter(`（零第二份过滤，R5）；`export` 恰 2（`ApiPanel` / `ApiPanelProps`） | 新增 |
| `ApiPanel` testid 全清单 | 边界 | 真实源逐字含 10 枚 testid（`archi-api-panel` / `-summary` / `-shape` / `-group` / `-group-trigger` / `-name` / `-dependency` / `-loading` / `-error` / `-empty`），`data-group` 三值 `ops` / `types` / `reexports` 与 `data-name` 在位 | 新增 |
| `asset()` 正常态基座（夹具口径自证，防回退） | 边界 | 真实测试源（`api-panel.test.tsx` 自身）：`asset()` 的缺省字面量含 `present: true` 与 `ops` / `types` / `reexports` 三组非空；落空态的四条用例（判序② / 不在盘 / 留白 / 不可解析）与「零取数」末拍在同一调用里显式写出 `ops: []` / `types: []` / `reexports: []`（本轮回溯 7 例的口径回退即判红） | 新增 |

> **夹具口径（本轮回溯修订，与文首三条同源）**: 上表除空态行外全部用例都跑在**正常态基座**（`asset()` 缺省 = `present: true` + 三组非空 + `categories` 非空 + `bytes` 非零 + `path` 非空）之上，覆写只改所写字段——摘要层七行（常显 / `path === null` / 体量不换算 / 体量边界 / 形状徽章 / 形状序 / 超长 path）与组层「缺省折叠」「点开组」「两级折叠幂等」正是靠这条口径才落四层而不是空态。落空态的四行（判序② / 不在盘 / 留白 / 不可解析）与「零取数」末拍 MUST 显式同时写 `ops: [], types: [], reexports: []`；「空组整组不渲」把另两组显式写 `[]`。本轮回溯的 7 例摘要层失败（`Unable to find an element by: [data-testid="archi-api-summary"]` 与徽章空数组）就是基座为空、单字段覆写把正常态用例变成空态用例所致，MUST NOT 用「组件正常落空态」解释为通过。

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `@tauri-apps/api/core` 的 `invoke` | `vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }))` + `vi.hoisted` 取 `invokeMock`；**不按命令名分发**（组件不消费任何命令），只做调用计数断言 —— 进程边界替身（jsdom 无 Tauri 宿主） | 「零取数」行；其余全部用例（计数恒 0 作反向锚） |
| 无 UI 原语替身 | `Badge` / `Button` / `Collapsible` / `CollapsibleContent` / `CollapsibleTrigger` / `ScrollArea` 真实渲染（折叠开合、徽章文案、ghost 触发器都是被测面；替身会让「缺省折叠」「角标恒可见」不可判） | 四层与折叠 / 徽章 / 名字行 / 模块清单 |
| 无 `surfaceUsage` 替身 | `api-panel` 与 `surface-usage` 的组合必须真实：替身会让「角标与清单同源」「透传走 `types` 表」两处失去判据（组件即使内联第二份过滤也照样绿） | 角标 / 清单 / 三条查表行 |
| 夹具构造器（无 fs / 无网络） | `asset(overrides: Partial<ArchiInterfaceAsset>)` **缺省即正常态**（`present: true` / `path` 非空 / `bytes` 非零 / `ops: ['load']` / `types: ['Session']` / `reexports: ['AgentInput']` / `categories` 非空 / `abstract` 一句判读），`overrides` 逐字段叠加（只改所写字段，三组不被清空）；空态 / 空组 / 零形状一律由**显式三组目标值**表达；`relation(from, to, { apis, types })` 沿既有 `relation()` 形制；`onFocus = vi.fn()`（被测 API 的显式入参，注入依赖） | 全部用例 |
| 零时钟 | 不装配 fake timers：本组件零 effect / 零间隔器，任何定时器出现都应使「零取数 / 源码自证」两行先红 | 全部用例 |

### packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

**粒度判定**：入口未声明 ⇒ **文件级**；本文件是**改动**文件（三处接线 + 一条导入），其既有测试 `components/architecture-panel.test.tsx` 挂整棵 `ArchitecturePanel`（左栏 + `CardHeader` 两态 + `CardContent` 三分段），是唯一能同时观察「分段名 / 文档段页签 / 画布 / 左栏」的挂载面 ⇒ 修改该文件（proposal AC-1 明写补在此处）。`MUST NOT` 另立独立集成测试章节或组合测试区。

**测试面**：`design.md` 公共 API 表对本文件**零条目**（`ArchitectureNode` 导出签名与调用面逐字不变）⇒ 测试面取文件公开导出（`ArchitectureNode`）+ `design.md`「修改文件」行的四项改动与 spec「测试增量」第二行（分段名断言）。

**查询锚**：沿用既有助手（`serveGraphAndDrift` / `callsOf` / `openGraph` / `switchTo` / `docTabs` / `archi-drawer-fqn` / `archi-element-tree` / `archi-canvas`），新增两枚：`interfaceOf(overrides)`（扩 `detailOf` 的 `assets.interface`）与 `apiGroupOf(group)`（`within` 定位组内触发器 / 名字行）。`MUST NOT` 以样式类名作查询挂钩。

#### 待测功能

- `ArchitectureNode(props)`（文件公开导出；签名逐字不变）: 分段容器的三处接线 —— ① `inspector` 解构多取 `relations`（`InspectorInputs` 既有字段，父级零改动）；② `TabsTrigger value="api"` 文案换「公共面」且 `value` 保留 `"api"`；③ `TabsContent value="api"` 的占位换 `ApiPanel`（六路入参：`asset = module.detail?.assets.interface ?? null` / `loading = module.loading` / `error = module.error` / `relations = inspector.relations` / `fqn = focused.fqn` / `onFocus = setFocusOverride`）
- `ArchitectureNodeViews` 零改动面（回归锚）: `Tabs` / `TabsList` 声明序、`TabsTrigger value="doc"` / `value="relations"`、文档段三文件页签与 `FileViewerBlock` 调用面、`NodeRelationGraph` 入参、`CardHeader` 两态、`data-testid="archi-canvas"` 逐字不动；`focus === null` 整块早退
- `views/architecture/index.ts` 导出面（零改动面回归锚）: 模块命名空间键集合恰 `['ArchitectureView']`；单条 `from './architecture-view'` 再导出语句；零 `ApiPanel` / `surfaceUsage` 导出（AC-8 的入口零导出增量，判据按文首插桩容忍纪律取语义面 + 字面量面，不做全文等值）

> 跨模块组合用例（模块行 → 聚焦切换 → 面板 / 左栏换面）挂靠本章：链路发起方是 `ApiPanel`，但最上层调用方与聚焦态持有者是 `architecture-node.tsx` 所在的容器链（`ArchitectureDashboard` → `ArchitectureNode` → `ApiPanel`），组合断言只能在整棵 `ArchitecturePanel` 的挂载面上成立。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `ArchitectureNode` 分段名换面 | 正向 | 聚焦任一元素后：右栏三段名依次 `['文档','公共面','关系图']`；`getByRole('tab', { name: '公共面' })` 命中，`queryByRole('tab', { name: '接口' })` 为零命中（AC-1 双钉，防文案静默漂移） | 新增 |
| `ArchitectureNode` 内部键 `value="api"` 保留 | 边界 | 源码自证 `architecture-node.tsx`：`<TabsTrigger value="api">` 与 `<TabsContent value="api">` 各恰一处、触发器文案逐字为 `公共面`、全源零 `>接口<`（`Tabs` `value` 不出线，只由源码形态钉住） | 新增 |
| 文档段三页签零随动 | 回归 | 既有 `docTabs()` 三例原样复跑：三路径非空 ⇒ `['文档','接口契约','接口代码']`；单路径 ⇒ 只出该页签；三路径全空 ⇒ 零页签；文案逐字不变（AC-1 后半 / R10） | 回归 |
| 公共面分段挂载 | 正向 | 切到「公共面」⇒ `archi-api-panel` 在场；`assets.interface`（`present: true`、`ops` 3 / `types` 2 / `reexports` 1）来自 `archi_module` 载荷 ⇒ 摘要 + `操作 (3)` / `类型 (2)` / `透传 (1)` 三组计数照出 | 新增 |
| 分段切换零取数 | 边界 | 「文档」→「公共面」→「关系图」往返后：`archi_module` / `archi_graph` / `archi_drift` / `archi_relation` 计数逐项不变（分段切换不是取数触发）；`read_file` 仍只在文档段发起 | 新增 |
| 组内交互零取数 | 边界 | 在「公共面」内展开组、展开名字：上述四条命令计数仍不变（分段内交互同样不取数） | 新增 |
| 四态接线（取数中） | 异常 | `archi_module` 挂起（Promise 不落）⇒ 切到「公共面」渲 `archi-api-loading`；`archi-canvas` 与左栏 `archi-element-tree` 照常渲染 | 新增 |
| 四态接线（取数失败） | 异常 | `archi_module` reject ⇒ 分段只落 `archi-api-error`（原文逐字）；`archi-drawer`（`CardHeader` 两态）与左栏三视图照常、`archi-canvas` 仍在（失败只落本分段，spec 的「不空白画布」） | 新增 |
| 四态接线（空态） | 边界 | 载荷 `present: false` ⇒ `archi-api-empty` 且文本逐字等于 `assets.interface.abstract`（接线取的就是 `detail.assets.interface`，不另拼判据） | 新增 |
| 载荷 `null` 兜底 | 边界 | `detail.assets.interface` 为 `null`（hook 未回 / `detail === null`）⇒ `ApiPanel` 收 `asset = null` 并落空态（`archi-api-empty`），零 panic、零组 | 新增 |
| 关系清单接线 | 正向 | 父级 `graph.relations` 含两条 `to === focused.fqn` 的声明（一条 `apis = ['load']`、一条 `types = ['Session']`）⇒ 分段内 `load` 依赖 1、`Session` 依赖 1（证明 `inspector.relations` 真的传进 `ApiPanel`，且不新取数） | 新增 |
| 模块行切聚焦（组合链路） | 正向 | 展开组 → 展开名字 → 点模块行（`App.Core`）⇒ `archi-drawer-fqn` 变为 `App.Core`、左栏元素树 `App.Core` 行取得聚焦态；`archi_graph` / `archi_drift` / `archi_relation` 计数不变；`archi_module` 只按既有 `useArchiModule` 对新元素重取（`callsOf('archi_module').at(-1)` 的 `element === 'App.Core'`，增量 = 既有消费点各一次）——不新增任何按分段的取数（口径见 `## 不可测试项 4`） | 新增 |
| 聚焦切换后分段恒在 | 边界 | 聚焦从「有接口资产」的元素切到「无接口资产」的元素 ⇒ 分段仍在（`archi-api-panel` 不卸载）且落空态，不空白 | 新增 |
| 越界态照渲三组 | 边界 | `detail.api.status = 'none'` 而 `assets.interface` 在盘且三组非空 ⇒ 分段照渲摘要与三组，页内零「无接口面」文案、零 `text-fail` 类红字、零「入口」组（AC-7 / R6） | 新增 |
| `focus === null` 早退 | 回归 | 既有 `focus === null` 空态用例复跑：只渲「未选中任何元素」，`ApiPanel` 不挂载、`archi_module` 零调用 | 回归 |
| 零外溢源码自证（`architecture-node.tsx` 结构面） | 边界 | `architecture-node.tsx` 全源：`CardHeader` 两态调用面（`<CardHeader>` / `<InspectorPanels {...inspector} />`）、`NodeRelationGraph` 六个入参逐字在位、三处 `TabsTrigger` 声明序 `doc → api → relations`（`indexOf` 相对序）、`data-testid="archi-canvas"` 在位。全部为字面量级断言（`toContain` / `indexOf` 相对序）——插桩只包表达式、不动这些字面量（文首插桩容忍纪律 ③） | 新增 |
| 入口导出面自证（`index.ts`，插桩中立） | 边界 | ① **语义面（主判据）**：`import * as architectureEntry from '../index'` ⇒ `Object.keys(architectureEntry)` 逐字 `['ArchitectureView']` 且 `typeof architectureEntry.ArchitectureView === 'function'`——新增任何导出（`ApiPanel` / `surfaceUsage`）即红；插桩只改模块体、不动导出名，故该判据在突变 harness 下天然成立（先例 `components/agent/index.test.tsx` 的键集合断言）。命名空间导入会连带 `architecture-view.tsx` 的模块图（只有定义、零 invoke 零渲染，既有调用计数断言不受影响）。② **字面量面（辅判据）**：读 `index.ts` 后不清洗也成立的三条——`/^export /gm` 命中恰 1、`from './architecture-view';` 在位、零 `ApiPanel` / `surfaceUsage` 子串。**MUST NOT** 写 `entry.trim()` 一类全文等值（沙箱副本前置 `// @ts-nocheck`，逐字等值在 harness 下恒红——本轮回溯 Mutation dry-run 的唯一红例） | 新增 |
| 既有面板级用例复跑 | 回归 | 缺省 1-hop 邻域 / 两态面板（`archi-drawer` ⇄ `archi-relation-info`）/ 左栏三视图与文件树懒取数 / 改档后刷新三触发 / 停摆与空模型早退等既有断言原样复跑（本变更零触及这些面） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有 `vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }))` + 按命令名分发（`archi_graph` / `archi_module` / `archi_drift` / `archi_file_tree` / `archi_set_gate` / `read_file` / 契约两命令）；`archi_module` 挂起与 reject 由返回的 Promise 直接控制（不替身 hook） | 全部用例（含四态接线与计数断言） |
| `@xyflow/react` 观测垫片 | 沿用既有：`ReactFlow` 包一层记录入参再交真实渲染（本变更新用例不切「关系图」，垫片只为既有用例保持原位，不新增垫片） | 既有关系图段用例复跑 |
| xyflow 度量垫片（`ResizeObserver` / `offsetWidth` / `DOMMatrixReadOnly` / `getBBox`） | 沿用既有环境垫片（环境缺口而非业务 mock），本变更新增断言不依赖它 | 既有图面用例复跑 |
| 无 `ApiPanel` / `surfaceUsage` 替身 | 真实渲染真实派生：模块行文案、角标、`onFocus` 链路都是被测面，替身会让「关系清单真的接线到位」「聚焦切换真的发生」不可判 | 公共面挂载 / 关系清单接线 / 模块行切聚焦 |
| 元素详情夹具 | 把既有 `detailOf(fqn)` 的 `assets.interface` 段抽成可覆写参数 `interfaceOf(overrides)`（八字段，`path` 可 `null`、`categories` 可 `{}`）；`api` 段亦可覆写（越界态取 `status: 'none'` + 在盘 schemaPath）。零 fs、零读盘 | 全部用例 |
| 零 fs（除源码自证） | 结构面只读 `architecture-node.tsx` 一个真实源（`readFileSync(resolve(process.cwd(), 'src/…'))`，先例同文件 `:2634` / `:2717`）；`index.ts` 的主判据改走**命名空间导入**（`import * as architectureEntry from '../index'`，零读盘），辅判据的读盘按文首「源码自证的插桩容忍纪律」做字面量级断言（`/^export /gm` 计数 / `toContain` / 子串否定），零全文等值——沙箱副本恒前置 `// @ts-nocheck`，`mutate` 面内文件另有三族探针；其余数据面全部由 `invoke` mock 供 | 零外溢源码自证 / 入口导出面自证 |

### packages/desktop/src/views/architecture/architecture-view.tsx -> packages/desktop/src/views/architecture/architecture-view.test.tsx

**粒度判定**：测试文件在 `Desktop.Views.Architecture` 的 `path`（`./packages/desktop/src/views/architecture/`）内、入口未声明 ⇒ **文件级**；本文件是**既有测试**，本次仅补 `archi_module` 夹具，断言语义逐条不变（本章迭代类型一律 `回归` / `修改`，零 `新增`）。它观察的是 spec MODIFIED「单一画布组件与两处挂载点」的**挂载点 A 组件面**（`ArchitectureView` 直挂 `ArchitecturePanel`）。

**测试面**：`design.md` 公共 API 表对本文件的被测源 `architecture-view.tsx` **零条目**（「零改动面」明写该文件全零 diff）⇒ 测试面取文件公开导出 `ArchitectureView({ root, mode })` 的既有断言面；本章**零新增待测行为**。

**查询锚**：沿用既有助手（`callsOf` / `countOf` / `element()` / `archi-chat-expand` / `archi-canvas` / `archi-element-tree` 等），新增 `moduleDetailOf(fqn): ArchiModuleDetail`（十字段构造器）。`MUST NOT` 以样式类名作查询挂钩。

#### 待测功能

- `ArchitectureView({ root, mode })`（文件公开导出；签名逐字不变）: 既有回归面——页头与分栏结构、默认收起与展开、会话取数与刷新语义、画布零放宽（零 `archi_set_gate`）、`root` / 停摆诊断；本次零行为变更
- `archi_module` 应答构造器 `moduleDetailOf(fqn): ArchiModuleDetail`: 十字段全给（`element` / `dependsOn` / `dependedBy` / `children` / `doc` / `api` / `resolvedEntry` / `fileHash` / `assets`（`topology` / `interface` / `doc`）/ `reading`），返回值显式标注 `ArchiModuleDetail`；`assets.interface` 取「不在盘」八字段（不改变既有断言），`element` 取该套件既有 `element()`（`ArchiElement` 全字段，含 `api`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 夹具适配（`archi_module` 十字段 + 类型标注） | 回归 | `moduleDetailOf()` 返回显式标注 `ArchiModuleDetail`、十字段齐备（`assets` 三段 + `interface` 八字段）⇒ `ArchitectureNodeViews` 渲染期求值 `module.detail?.assets.interface` 不再抛 `TypeError`、整树不再卸载（本轮回溯 8 例的根因）；断言语义零变更 | 修改 |
| 页头与分栏结构 | 回归 | 既有用例复跑：页头两件（标题 → 刷新）在分栏之上、左栏 `archi-element-tree` / 右栏 `archi-canvas` 在场 | 回归 |
| 默认收起与展开（2 例） | 回归 | 首拍即窄条（展开体缺席）、窄条 `archi-chat-expand` 进入展开体；「收起Agent」两拍互逆（自持折叠态） | 回归 |
| 会话取数与刷新语义（2 例） | 回归 | 收起态唯一启动 invoke 为 `archi_graph`、展开面板不开历史零清单 invoke；点刷新 → `archi_graph` 同 root 重发恰一次、面板开合不触发 | 回归 |
| 画布零放宽（2 例） | 回归 | full 模式 readonly 文案逐字、无改档控件、零 `archi_set_gate`；写后面板侧发送并收口后 `archi_graph` 零重发（假计时器 120s 亦零新增） | 回归 |
| `root` / 停摆诊断 | 回归 | `archi_graph` 返回诊断 ⇒ 画布停摆面板呈 `file:line` 清单；刷新后从正常切到停摆 | 回归 |
| `archi_graph.relations` 两清单补齐 | 回归 | 该套件现有关系夹具补 `apis: []` / `types: []`（`ArchiRelation` 两清单必填、字段不省略）；既有断言零变更 | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有按命令名分发；`archi_module` 改由 `moduleDetailOf(fqn)` 直出（显式标注 `ArchiModuleDetail`） | 全部用例 |
| `archi_graph` 应答 | 沿用既有（两元素 + 一条关系 + 可切 `diagnostics`）；关系补 `apis: []` / `types: []` | 全部用例 |
| 无 `ApiPanel` / `surfaceUsage` 替身 | 真实渲染：本套件不切「公共面」，但 `ArchitectureNodeViews` 渲染期即构造 `ApiPanel` 元素——接线必须真实，否则夹具缺口会被替身掩盖 | 全部用例 |
| 环境垫片 | 沿用既有 `ResizeObserver` / `offsetWidth` / `offsetHeight` / `DOMMatrixReadOnly` / `getBBox`（环境缺口，不是业务 mock） | 全部用例 |
| 零 fs | 本章零源码自证用例，零 `readFileSync` | — |

### packages/desktop/src/app.tsx -> packages/desktop/src/app.test.tsx

**粒度判定**：`app.test.tsx` 位于 `packages/desktop/src/`（`Desktop` 的 `path`）、入口未声明 ⇒ **文件级**；**既有测试**，本次仅补 `archi_module` 夹具。它观察的是**挂载点 A 的路由入口**（`#/architecture` → `ArchitectureView` → `ArchitecturePanel`），也是本轮回溯 7 例的落点。

**测试面**：`design.md` 公共 API 表对 `app.tsx` 零条目（「零改动面」）⇒ 取文件公开导出 `App`（默认导出，签名零变更）的既有断言面；本章零新增待测行为。

**查询锚**：沿用既有 `countOf` 与 `screen` 查询（`nav-architecture` / `nav-changes` / `archi-canvas` / `archi-element-tree` 等），新增 `moduleDetailOf(fqn): ArchiModuleDetail`。`MUST NOT` 以样式类名作查询挂钩。

#### 待测功能

- `App()`（`src/app.tsx` 默认导出；签名逐字不变）: 既有回归面——架构页路由（`#/architecture`）、三值 `kind` 夹具、侧栏进入与切回、切走再切回重发 `archi_graph`、三条零文件树取数
- `ARCHI_ELEMENTS` 元素夹具: 每项补 `api`（`ArchiElement` 必填）——补齐后才能在 `ArchiModuleDetail.element` 位上编译
- `archi_module` 应答构造器 `moduleDetailOf(fqn): ArchiModuleDetail`: 同上的十字段全文（`assets.interface` 取「不在盘」），显式标注 `ArchiModuleDetail`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 夹具适配（元素 + 详情 + 类型标注） | 回归 | `ARCHI_ELEMENTS` 每项补 `api`（与 `kind` / `gate` 同风格的字面量断言）；`archi_module` 应答改 `moduleDetailOf(...)` 并显式标注 `ArchiModuleDetail`，删掉不在类型内的 `docs` / `warnings` ⇒ 渲染期零 `TypeError`、`nav-*` 与 `archi-canvas` 恢复在场；断言语义零变更 | 修改 |
| 架构页路由（`#/architecture`） | 回归 | 既有用例复跑：hash 落 `#/architecture` 时渲染架构页并激活 `nav-architecture` | 回归 |
| 三值 `kind` 夹具 | 回归 | 既有 `expectTypeOf` 断言复跑（`domain` 由类型层拒绝） | 回归 |
| 侧栏进入与切回复原 | 回归 | 既有用例复跑：从侧栏进入架构页、切回变更页时分支卸载 / 挂载 | 回归 |
| 切走再切回重发 `archi_graph` | 回归 | 既有用例复跑：挂载触发重发、不做跨挂载缓存 | 回归 |
| 零文件树取数（3 例） | 回归 | 既有用例复跑：hash 直入 / 侧栏进入 / 切走再切回三次各零 `archi_file_tree` | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有单点 `mockImplementation` 按命令名分发；`archi_module` 改 `moduleDetailOf(ARCHI_ELEMENTS[0].fqn)` | 全部用例 |
| `archi_graph` 应答 | 沿用既有 `ARCHI_ELEMENTS` + `relations: []`（空数组无形，无需补两清单） | 全部用例 |
| 无 `ApiPanel` / `surfaceUsage` 替身 | 真实渲染：`ArchitectureNodeViews` 渲染期即构造 `ApiPanel` 元素 | 全部用例 |
| 零 fs / 无图面环境垫片 | 该套件零 `readFileSync`、零 xyflow 度量依赖 | — |

### packages/desktop/src/views/changes/change-detail-view.tsx -> packages/desktop/src/views/changes/change-detail-view.test.tsx

**粒度判定**：`change-detail-view.test.tsx` 位于 `packages/desktop/src/views/changes/`（`Desktop.Views.Changes` 的 `path`）、入口未声明 ⇒ **文件级**；**既有测试**，本次仅补 `archi_module` 夹具。它观察**挂载点 B**（change 详情页「架构」页签 → `ArchitecturePanel`），也是本轮回溯 2 例的落点。

**测试面**：`design.md` 公共 API 表对本文件零条目 ⇒ 取文件公开导出 `ChangeDetailView`（签名零变更）的既有断言面；本章零新增待测行为。

**查询锚**：沿用既有（`detail-tab-flow` / 架构页签 / `countOf` 等），新增 `moduleDetailOf(fqn): ArchiModuleDetail`。

#### 待测功能

- `ChangeDetailView()`（文件公开导出；签名逐字不变）: 既有回归面——架构页签挂载时卸载流程图、切回复原；未激活架构页签时零 archi 取数、首次激活一次、反复切换每次各一次
- `ARCHI_ELEMENTS` 元素夹具: 每项补 `api`
- `archi_module` 应答构造器 `moduleDetailOf(fqn): ArchiModuleDetail`: 十字段全文（`assets.interface` 取「不在盘」），显式标注 `ArchiModuleDetail`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 夹具适配（元素 + 详情 + 类型标注） | 回归 | `ARCHI_ELEMENTS` 每项补 `api`；`archi_module` 应答改 `moduleDetailOf(...)` 并显式标注 `ArchiModuleDetail`，删掉不在类型内的 `docs` / `warnings` ⇒ 详情页不再整树卸载；断言语义零变更 | 修改 |
| 架构页签挂载与卸载 | 回归 | 既有用例复跑：切到架构页签挂载画布并卸载流程图，切回后复原 | 回归 |
| 架构页签取数纪律 | 回归 | 既有用例复跑：未激活时零 archi 取数、首次激活发起一次、反复切换每次各一次 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有按命令名分发；`archi_module` 改 `moduleDetailOf(...)` | 全部用例 |
| 元素 / 详情夹具 | `ARCHI_ELEMENTS` 补 `api`；既有详情等待装置（`releaseDetail` 一类）零改动 | 全部用例 |
| 无 `ApiPanel` / `surfaceUsage` 替身 | 真实渲染：架构页签激活后 `ArchitectureNodeViews` 即构造 `ApiPanel` 元素 | 全部用例 |
| 零 fs | 本章零源码自证用例，零 `readFileSync` | — |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|----------|----------|--------------------|------|
| `Desktop.Views.Architecture` | —（本次新增 / 修改的三处源文件 `lib/surface-usage.ts`、`components/dashboard/api-panel.tsx`、`components/dashboard/architecture-node.tsx` 均已有直接文件级章节） | —（无间接覆盖项） | 入口未声明 ⇒ 文件级降级：每处源文件本身就是测试单元，行为由本章直接用例观察，无需另设「内部文件经入口间接覆盖」的登记 |

> 说明：本变更零新增 / 修改其他文件 —— `components/dashboard/architecture-dashboard.tsx`、六个 fetch hook、`lib/fqn.ts` / `lib/marks.ts` / `lib/drift-marks.ts`、两态面板与三视图、`components/graph/**`、`index.ts` 均为零改动面（`design.md`「零改动面」逐行），按口径**不登记**，其既有测试原样保留；`packages/desktop/package.json` 属 `### 无归属`、只承载版本行，无测试单元（`## 不可测试项 5`）。
>
> **不属本表范围**：`architecture-view.test.tsx` / `app.test.tsx` / `change-detail-view.test.tsx` 三套件是**测试文件的夹具适配**（无源码改动），已在 `## 单元测试` 各有独立文件级章节，不是「内部文件经入口间接覆盖」，故不进本表；`design.md` 与 proposal 均未改动它们的被测源文件（`architecture-view.tsx` / `app.tsx` / `change-detail-view.tsx` 零 diff）。

---

## 不可测试项

1. **入口未声明 ⇒ 文件级降级（合法状态，建议补入口）**：`archi_module Desktop.Views.Architecture` 的 `resolvedEntry = { path: null, absence: "undeclared", problem: "未声明 `entry`（设计阶段）…" }`。本相位按口径降级为三个源文件级章节 + 三套既有挂载点套件的回归适配章节、**零模块级章节**，且 MUST NOT 自行补模型声明或按语言约定推定入口（`index.ts` 是目录导出面事实，不是模型 `entry`）。**建议**：在模型登记面为 `Desktop.Views.Architecture` 写显式 `entry`（或 `entry = "none"` 明说无入口），下一轮登记相位落；本轮只记不改。

2. **契约面缺口：接口定义在盘但留白（`$defs {}` + `properties {}`），无有效契约**：`Desktop.Views.Architecture.schema.json` 436 字节、零 op、零具名类型（`assets.interface.abstract = 「接口面留白（schema 在盘且无 op / 无类型）」`）⇒ 测试面按口径退回 `design.md` 的公共 API 两张表。两侧点名：**design 侧** 4 条 —— `surfaceUsage`（公共函数）、`ApiPanel`（公共函数）、`SurfaceUsage`（类型定义）、`ApiPanelProps`（类型定义）；**契约侧** 0 条。缺口性质是**判定结论**（D-12：两者均为元素内部件，文件级导出、不经 `index.ts` 外露，`React.JSX.Element` / `Map` 亦无契约词汇可落），**不是漏登记**；proposal §架构写面与本相位均 MUST NOT 写 `.schema.json`（`git status` 零命中 `models/**/*.schema.json` 属写面读数）。后果：两条新符号的行为只能在文件级直接观察（`surface-usage.test.ts` / `api-panel.test.tsx`），契约面不提供任何回归锚；若将来把 `ApiPanel` 升格公共面，须同批写接口定义并重跑本相位。

3. **spec delta 文本形态（AC-9）**：一个能力目录 `desktop-archi-canvas`、`## MODIFIED Requirements` ×1（8 个 scenario 逐字保留 + 追加 1 ⇒ 9）与 `## ADDED Requirements` ×1（10 个 scenario）、每条 `### Requirement` 带 SHALL / MUST、`#### Scenario:` 标记恰 4 个 `#`、`## Module Contract` 四类表齐备 + 测试增量三行 —— 规格文本形态核对，不是代码测试面。

4. **口径缺口：AC-2 后半 / spec 场景「模块行切聚焦且零取数」的「调用计数均不变」与既有取数纪律冲突（两侧点名，本相位不静默择一）**：spec `desktop-archi-canvas` ADDED 段的 scenario「模块行切聚焦且零取数」写「点击前后 `archi_module` / `archi_relation` / `archi_graph` 的调用计数均不变」，proposal AC-2 同义；而 `hooks/use-archi-module.ts` 的 effect 依赖 `[root, fqn]`（`fqn` 变化即重取），既有用例 `architecture-panel.test.tsx:1139–1146` 已断言「点元素树切聚焦后 `archi_module` 带上新 fqn」。点模块行就是把聚焦切到声明者 ⇒ `archi_module` 必然新增（每个消费点一次：`CardHeader` 的 `ModelInfo` + `ArchitectureNodeViews`），逐字「计数均不变」不可能成立。本稿按**设计意图（零新增取数通道）**表达用例：分段内交互（切态 / 展开组 / 展开名字）零 invoke；点模块行只经 `onFocus` 切换聚焦，`archi_graph` / `archi_drift` / `archi_relation` 恒不变，`archi_module` 仅为既有 hook 对新元素的详情重取（详见本章 `architecture-node` 章「模块行切聚焦」与 `api-panel` 章「零取数」两行）。要让逐字判据成立，须改 spec 措辞或改 hook 缓存策略 —— 两者都不在本变更范围，登记待裁。

5. **零后端与版本（AC-10）**：`git diff --name-only` 零命中 `src-tauri/**`（含 `crates/core/archi/**` / `crates/infra/archi/**` / `src/**`）、`src/types/generated/**`、`models/**/*.schema.json`、`.i.*`；`archi_drift` 仍 54 元素 / 142 关系 / `byGate.off = 54` / `structuralErrors = []` / `errors = 0` / `warnings = 27` / `suppressed = 1` / `apiFindings.total = 94`；`packages/desktop/package.json` 的 `0.7.50 → 0.7.51`、`src-tauri/Cargo.toml` 的 crate 版本行逐字不变 —— 文件读数与 `git status` 事实；仓库无「断言版本号」的测试约定，`package.json` 亦不落任何元素 `path` 覆盖（`### 无归属`），故无测试单元。

6. **架构写面（AC-11）**：模块文档 `.dev-team/architecture/models/Desktop/Views/Architecture.md` 初稿已在工作树（238 行 / 21014 字节，`assets.doc.headings` 已含「公共面分段」；本相位只复核、零改写，D-13）；接口定义零写入（见本条 2）；拓扑与登记零改动（零 `archi_element` / `archi_relation` 调用、`entry` 保持未声明、`relation.apis` / `types` 不回填）；零 `archi_generate`（`.i.*` 逐字节不变）—— 都是写入事实与 `git status` / `archi_drift` 读数；文档正文无「断言文档文本」的测试约定，不设测试单元。

7. **AC-8 的零 diff 读数组**：`components/dashboard/architecture-dashboard.tsx`、六个 fetch hook（`use-archi-module` / `use-archi-graph` / `use-archi-drift` / `use-archi-file-tree` / `use-archi-api-check` / `dashboard/use-archi-relation`）、`lib/fqn.ts` / `lib/marks.ts` / `lib/drift-marks.ts`、两态面板（`model-info.tsx` / `relation-info.tsx`）、文档段与关系图段、左栏三视图的**零 diff**是 `git status` 读数，不设测试单元（其行为由既有用例原样复跑兜底）；其中 `index.ts` 的零导出增量已由 `architecture-node` 章的「入口导出面自证（`index.ts`，插桩中立）」一行在测试面钉住（命名空间键集合为主、字面量面为辅），不重复登记。

8. **本轮回溯的销账口径（不是不可测项，登记在此保结构完整）**：`reports/test/packages_desktop_vite-plus/report.json` 的 24 例测试失败与 `reports/test/exec-outputs/` 末号日志的 **1 例突变 dry-run 红**已全部转化为**可测的判据 / 夹具口径**，无一项转交检查工具。
   - **① 摘要层 7 例**（`api-panel.test.tsx`，报错形态 `Unable to find an element by: [data-testid="archi-api-summary"]` 与徽章空数组）：根因是 `asset(overrides)` 缺省为空三组，摘要层用例只覆写 `path` / `bytes` / `categories` 时把基座清空 ⇒ 面板按契约（三组全空即空态）正确落空态。销账落点：文首夹具口径第一条 + `api-panel` 章用例表下的夹具口径注记 + 该章 `#### Mock策略` 的夹具构造器行——**正常态基座 = 三组非空**，空态用例显式三组全空（`present: false` 单独不足以落空态）。
   - **② 其余 17 例**（`app.test.tsx` 7 例 / `architecture-view.test.tsx` 8 例 / `change-detail-view.test.tsx` 2 例，报错形态 `body` 空 `<div />`）：根因是三套件的 `archi_module` mock 只给七字段、缺 `ArchiModuleDetail` 必填的 `assets`，`architecture-node.tsx` 新接线 `module.detail?.assets.interface` 在 `ArchitectureNodeViews` 渲染期抛 `TypeError` ⇒ 整树卸载。销账落点：文首夹具口径第三条 + `## 单元测试` 末三章（`architecture-view` / `app` / `change-detail-view`）的夹具适配用例 + `## 验收范围` AC-2 / AC-8 行的回归列——三套件的 `archi_module` 应答统一走 `moduleDetailOf(fqn): ArchiModuleDetail`（十字段全给、显式标注类型防漂移），元素夹具补 `api`，删除类型外的 `docs` / `warnings`，`architecture-view.test.tsx` 的关系夹具补 `apis` / `types` 两清空数组。
   - **③ 突变 dry-run 1 例**（`architecture-panel.test.tsx` 的「零外溢源码自证」一行，报错形态 `expected '// @ts-nocheck\nexport { Architecture…' to be 'export { ArchitectureView } from \'./…'`）：根因是 `views/architecture/index.ts` 走了**全文等值**（`entry.trim()` 对单行导出的字面量），而 Stryker 沙箱副本前置注入 `// @ts-nocheck`（`disableTypeChecks`：全量 `.ts` / `.tsx` 均有，含测试文件与 `mutate` 面外文件；`mutate` 面内另有三族探针），逐字等值在 harness 下**恒失败**、与源码是否正确无关。销账落点：文首「源码自证的插桩容忍纪律」四条 + `architecture-node` 章的**两行**（结构面 + 入口导出面）——入口导出面主判据改为命名空间键集合 `Object.keys(architectureEntry)`（插桩只改模块体、不动导出名），辅判据改字面量面（`/^export /gm` 命中恰 1 / `from './architecture-view';` 在位 / 零 `ApiPanel` / `surfaceUsage` 子串），MUST NOT 再出现任何 `trim()` 等值；该章 `#### Mock策略` 的「零 fs」一行同批改为「主判据零读盘 + 辅判据字面量级」。
   - **明确不做（回溯红线）**：MUST NOT 改源码为 `detail?.assets?.interface` 一类加防御——`assets` 在 `ArchiModuleDetail` 中必填，防御只生出不可测分支；MUST NOT 用断言容忍整树卸载，也 MUST NOT 把三套件的夹具补齐扩成新断言面；同样 MUST NOT 为「过 harness」而删掉入口导出面自证行或把它降级成单条 `toContain`——本轮只换观测方式（语义面 + 字面量面），判据强度不撤（AC-8 的「只导出那一支」仍须可判红）。
