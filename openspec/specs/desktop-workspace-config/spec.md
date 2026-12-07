# desktop-workspace-config Specification

## Purpose

定义 desktop 工作区配置能力：core/config crate 的配置读取与校验契约（校验以 `core/config` 实现为权威 + `config.schema.json` 静态镜像双断言、默认值填充、passthrough、不复刻吞错的 `ConfigReport` 信封）、`projects` 项目协议（目录锚点 / 编码语言标注 / 项目间依赖声明 / 安装命令覆盖）的语义边界与消费点纪律、`workspace_config` 命令轨道、`/config` 配置页的呈现面（左栏常驻 config 会话 + 右栏配置呈现 + 交互唯一写回入口）与显式刷新取数模型，以及 `config.json` 文件名字面量隔离执法与测试纪律。

## Requirements

### Requirement: 配置解析 core crate

Rust 侧 SHALL 新增 crate `crates/core/config`（裸名 `config`），承载工作区 `config.json` 的读取、解析、校验与默认值填充：

- 依赖 SHALL 仅 `foundation`（workspace 内，取 config.json 路径）+ `serde` / `serde_json` / `specta`；MUST NOT 依赖 `workflow` / `agent` / 任何 infra crate，MUST NOT 依赖 Tauri；
- 入口 API SHALL 为 `load(root) -> ConfigReport`（函数签名形态 design 定夺），`ConfigReport` SHALL 为 `{ config, diagnostics }` 信封：`config` 为**永远合法**的完整配置（违例字段以默认值填充），`diagnostics` 记录违例细节（哪项非法、哪些字段吃了默认、文件缺失等）；
- 校验规则 SHALL 以 `core/config` **现行实现为权威**（`KNOWN_KEYS` 八项键集（含 `projects`）、`TestFramework` 八值枚举（`jest` / `vitest` / `vite-plus` / `bun` / `rust` / `node-test` / `go` / `pytest`）、数值阈值 0–100 值域（coverage lines / branches / functions、mutation score）、`tests[].root` 非空且 MUST NOT 含 glob 通配符（`*` `?` `{` `[`）、`projects[].root` 非空且 MUST NOT 为绝对路径 / 含 `..` 段 / `:` / glob 通配符（拒绝理由：该路径会成为依赖安装命令的进程 cwd——逃出执行根即逃出沙箱，谓词本身零改动）、`projects[].language` 只校验类型（内容零校验：无白名单 / 无归一 / 无交叉校验）、`projects[].depends_on` 只校验类型（内容零校验：无引用 / 自引用 / 成环 / 去重判定）、`projects[].install` 非空字符串校验（空串 / 纯空白 / 非字符串 → 未设 + `InvalidValue`，内容零执行前校验）、`schema` 字段字面量 `spec-driven`、顶层未知字段 passthrough 保留）：原对齐源（CLI zod `config.schema.ts`）已随插件退役删除，MUST NOT 再作为权威或对齐断言的目标；机器可读镜像见「`config.schema.json` 静态镜像与实现一致性」requirement；
- 默认值 SHALL 为：coverage lines 70 / branches 60 / functions 65、mutation score 60、suite `cwd` `.`、`tests` `[]`、`projects` `[]`、`schema` `spec-driven`——数值以本 spec 与 `core/config` 实现为权威，原对齐源（CLI `defaults.ts`）已随插件退役删除，MUST NOT 再出现「对齐 `defaults.ts`」类断言或注释；
- `tests[].mutation.ignore_patterns` SHALL 为**可选字符串数组**（Stryker sandbox 复制排除 glob，相对 mutation 执行目录）：缺失 / 显式 null → `None` 且**零诊断**（执行侧不注入该键）；全字符串数组 → `Some` 原样保留（保序、不去重、不 trim、零内容校验）；非数组或元素混入非字符串 → `None` + `InvalidValue`（path `tests[i].mutation.ignore_patterns`）。磁盘面键名为 `ignore_patterns`，线面键名为 `ignorePatterns`（`MutationConfig` 的 camelCase 序列化）；`to_file_value` SHALL 将其归一回 `ignore_patterns`，MUST NOT 以 camelCase 落盘（否则下次读取作为 unknown 子键静默丢弃）。消费语义（`Some` 原样注入 Stryker `ignorePatterns`；`None` 不注入）见 desktop-mutation-testing「sandbox 落位与清理时点」；
- `projects` SHALL 为顶层数组（元素 `{ root: string, language?: string, depends_on?: string[], install?: string }`，字段集封闭，承载项目锚点声明 —— 目录锚点 + 编码语言标注 + 项目间依赖声明 + 安装命令覆盖）：缺失 / 显式 null → 空列表且**零诊断**（「有配置才按项目根扫描」）；非数组 → 空列表 + `InvalidValue`（path `projects`）；元素非对象或 `root` 缺失 / 非法（空串、非字符串、绝对路径、`..` 段、`:`、glob 通配符）→ 该元素剔除 + `InvalidValue`（path `projects[i]` / `projects[i].root`）；合法元素保序保留，`root` 为相对**执行根**的项目目录（git 根 workspace 下执行根即 worktree 根；workspace root 为仓库子目录时执行根为 `worktree/<rel>`，见 desktop-change-worktree「子目录 workspace 的执行根对齐」——`rel` 本身 MUST NOT 出现在配置里）；元素内其余子键静默忽略（沿现状处置，零诊断）；
- `projects[].language` SHALL 为**开放字符串**（编码语言标注，如 `rust` / `typescript`）：缺失 / 显式 null → `None` 且**零诊断**；字符串 → `Some` 原样保留（MUST NOT trim、MUST NOT 大小写 / 别名归一、MUST NOT 白名单校验、MUST NOT 与 `tests[].framework` 交叉校验）；非字符串 → `None` + `InvalidValue`（path `projects[i].language`）；该字段 MUST NOT 影响元素去留（元素身份只由 `root` 决定）；
- `projects[].depends_on` SHALL 为**字符串数组**（依赖的项目根，值宜为某个 `projects[].root`——镜像 description 可作提示文案，非断言）：缺失 / 显式 null → `None` 且**零诊断**；全字符串数组 → `Some`（保序、不去重、**零引用校验**：悬空 / 自引用 / 成环 / 重复项一律原样保留且零诊断，脏数据免疫责任在消费侧，见「项目协议语义边界与消费点纪律」）；非数组或元素混入非字符串 → `None` + `InvalidValue`（path `projects[i].depends_on`）；该字段 MUST NOT 影响元素去留；
- `projects[].install` SHALL 为**非空字符串**（依赖引导安装命令覆盖）：缺失 / 显式 null → `None` 且**零诊断**；非空字符串 → `Some` 原样保留（不 trim）；空串 / 纯空白 / 非字符串 → `None` + `InvalidValue`（path `projects[i].install`）；该字段 MUST NOT 影响元素去留；消费语义（替代该项目的 lockfile 扫描，cwd = 项目目录）见 desktop-change-worktree「确定性依赖 bootstrap」；
- `projects` 元素字段集 SHALL 封闭为 `root` / `language` / `depends_on` / `install` 四项：运行策略常量（active 建档数上限、worktree 磁盘门槛等）MUST NOT 经该键承载；
- CLI `readConfig` 的「非法即静默整体回默认」吞错语义 SHALL NOT 复刻：任意输入（缺失文件、坏 JSON、字段非法）MUST NOT 使 `load` 失败收场——产出合法 config + diagnostics；非法输入产出的 config SHALL 能通过同一套校验（自洽不变量）；
- config.json 路径 SHALL 经 `foundation::layout` 的路径解析取得，crate 内 MUST NOT 出现 `config.json` 文件名字面量（隔离执法见 desktop-crate-layout 增量）。

#### Scenario: 合法配置原样呈现

- **WHEN** 对含合法 config.json 的工作区调用 `load`
- **THEN** 返回的 config 逐字段等于文件内容（passthrough 未知字段保留），diagnostics 为空

#### Scenario: 非法字段默认值填充并记 diagnostics

- **WHEN** config.json 含非法值（如 framework 为枚举外值、mutation score 为 200、suite root 含 `*`、`schema` 为非 `spec-driven` 字面量）
- **THEN** `load` 不失败：对应字段以默认值填充，diagnostics 逐项记录违例位置与所落默认值，其余合法字段原样保留

#### Scenario: 缺省字段默认值填充

- **WHEN** config.json 未设 coverage 阈值、未设 `tests`、未设 suite `cwd`
- **THEN** config 中 coverage 为 70 / 60 / 65、`tests` 为 `[]`、suite `cwd` 为 `.`，diagnostics 注明这些字段来自默认值而非文件

#### Scenario: mutation 排除面合法保留与非法诊断

- **WHEN** config.json 的某 suite 设 `mutation.ignore_patterns: ["legacy/**"]`
- **THEN** `load` 原样保留该数组（`Some`、保序）、零诊断；线面为 `ignorePatterns`、文件面经 `to_file_value` 回写为 `ignore_patterns`
- **WHEN** 该字段为非数组或混入非字符串
- **THEN** 字段按未设处理（`None`）并记 `InvalidValue`（path `tests[i].mutation.ignore_patterns`），suite 本身保留
- **AND** 未设 `projects` 时 config 的 `projects` 为 `[]` 且不产生诊断

#### Scenario: 缺失与坏 JSON 不失败

- **WHEN** 工作区无 config.json，或 config.json 为非法 JSON 语法
- **THEN** `load` 均返回合法报告：config 为默认值填充，diagnostics 区分「文件缺失」与「JSON 语法非法」两种情形供上层呈现

#### Scenario: projects 缺省与 null 静默空列表

- **WHEN** config.json 未设 `projects` 或显式设为 `null`
- **THEN** config 的 `projects` 为空列表，diagnostics **不新增任何条目**（区别于 `tests` 的 DefaultApplied 口径）

#### Scenario: projects 非法元素逐项剔除

- **WHEN** `projects` 数组含非对象元素，或元素 `root` 为空串 / 非字符串 / 绝对路径 / 含 `..` 段 / `:` / glob 通配符
- **THEN** 该元素被剔除并在 `projects[i]` / `projects[i].root` 记 `InvalidValue`，合法元素按原序保留，`load` 不失败

#### Scenario: projects 非数组落空列表并记 InvalidValue

- **WHEN** `projects` 为对象 / 字符串 / 数字 / 布尔等非数组值
- **THEN** config 的 `projects` 为空列表，diagnostics 在 path `projects` 记 `InvalidValue`

#### Scenario: projects 元素 language 与 depends_on 原样保留

- **WHEN** `projects` 为 `[{"root": "a", "language": " TypeScript ", "depends_on": ["b", "b", "ghost"]}, {"root": "b"}]`
- **THEN** 首元素 `language` 为 `" TypeScript "`（不 trim、不归一、不校验）、`depends_on` 为 `["b", "b", "ghost"]`（保序、不去重、悬空项原样在案）；次元素两字段为 `None`；diagnostics **不新增任何条目**

#### Scenario: projects 元素软规则字段类型违例

- **WHEN** 某元素 `language` 为非字符串（数字 / 对象 / 数组），或 `depends_on` 为非数组 / 混入非字符串元素
- **THEN** 该字段落 `None` 并在 `projects[i].language` / `projects[i].depends_on` 记 `InvalidValue`；该元素本身**仍在案**（仅 `root` 决定去留），同元素其余合法字段原样保留

#### Scenario: 软规则字段不影响自洽不变量

- **WHEN** 含 `language` / `depends_on` / `install` 的合法 config 重序列化回 `Value` 再经同一组装
- **THEN** 二次组装零诊断（三字段回写形态可被判为合法），`config` 输出仍是同一套校验可接受的合法配置

#### Scenario: install 覆盖合法与非法两形态

- **WHEN** `projects` 元素为 `{"root": "web", "install": "corepack pnpm install --frozen-lockfile"}` 或 `{"root": "web", "install": ""}` / `{"root": "web", "install": 5}`
- **THEN** 前者 `install` 原样保留且零诊断；后两者 `install` 落 `None` 并在 `projects[0].install` 记 `InvalidValue`，元素本身仍在案（仅 `root` 决定去留）

#### Scenario: 项目根对位执行根

- **WHEN** 子目录 workspace（`rel = packages/desktop`）配置 `projects: [{ root: "." }]` 并创建 change
- **THEN** bootstrap 的执行根为 `host/packages/desktop`，项目 `root` 解析为 `<执行根>/.`（即执行根自身），安装命令 cwd 落在该子树内；配置中不出现 `rel` 段；`..` 与绝对路径仍按既有谓词拒绝（零放宽）

#### Scenario: 路径经 foundation 取得

- **WHEN** 审查 `crates/core/config` 源码
- **THEN** config.json 路径来自 `foundation::layout` 的解析函数，crate 内无 `config.json` 字面量、无第二处路径拼接

#### Scenario: 校验权威单源

- **WHEN** 审查 `core/config` 的校验规则来源（实现常量、注释、测试断言）
- **THEN** 权威只指向本 spec 与 `core/config` 实现（含 `config.schema.json` 镜像的双断言）
- **AND** 无「逐条复刻 CLI zod schema」「默认值对齐 CLI `defaults.ts`」类断言或注释残留（参照物已删除）

### Requirement: `config.schema.json` 静态镜像与实现一致性

`crates/core/config` SHALL 在 crate 内自持机器可读 schema 镜像，作为编辑器 `$schema` 补全的唯一来源：

- 落位 SHALL 为 `crates/core/config/config.schema.json`，与校验实现（`KNOWN_KEYS` / `TestFramework`）物理相邻；内容 SHALL 与实现字段面一致——**迁入时逐字承接，此后手工维护**（不再由任何代码生成），实现侧字段面变更 SHALL 在同一 commit 内同步镜像（含 `projects.items.properties` 的软规则字段）；
- 镜像 SHALL 由同 crate 的一致性断言守护（两断言恒在，缺一即视为漂移无人拦）：`KNOWN_KEYS` 八项键集 == `schema.properties` 键集；`TestFramework` 八值枚举 == `tests.items.properties.framework.enum`。断言 SHALL 经 `include_str!` 或等价 crate 内读取路径取得镜像，MUST NOT 为此在实现侧新增导出；
- 软规则字段（`projects.items.properties` 的 `language` / `depends_on` / `install`）SHALL 只以 `type` + `description` 入镜像，MUST NOT 为其新增严于实现的约束（协议层零校验 / 非空校验在组装层；同步纪律由本节与「项目协议语义边界与消费点纪律」承载）；`depends_on` 的 description SHALL 以「值宜为某个 `projects[].root`」形态作**提示文案**，MUST NOT 写成强制约束；`install` 的 description SHALL 点明非空与「替代 lockfile 扫描」语义；
- 镜像 MUST NOT 参与 tauri bundle 打包（编辑器消费走 GitHub raw URL），MUST NOT 改变包体积；
- 镜像 MUST NOT 破坏 `desktop-crate-layout` 的隔离禁令（产品 `.rs` 的 `config.json` 字面量禁令与 `openspec` 目录名禁令照旧；镜像只由 `*_test.rs` 读取）；
- 引用方 `$schema` SHALL 指向仓库内该路径的 raw URL（`…/master/packages/desktop/src-tauri/crates/core/config/config.schema.json`），MUST NOT 保留指向已删插件 `bin/` 目录的旧 URL；唯一引用方 `.dev-team/config.json` 的值 SHALL 按逐值清单（位置 / 旧值 / 新值，见该 change 的 design 与 tasks）以值级替换回填，回填后 MUST NOT 含旧资产路径（不变量见 `repo-surface-scope`）——本 crate 侧的可执行职责是「镜像在案且与实现字段面一致」与「目标 URL 尾路径与仓库内现存路径同形」。

#### Scenario: 双断言拦住漂移

- **WHEN** 增删 `KNOWN_KEYS` 一项或增删 `TestFramework` 一个变体而未同步 `config.schema.json`
- **THEN** 同 crate 的一致性断言失败并指认漂移方向（键集差异 / 枚举差异）

#### Scenario: 镜像与实现现状对齐

- **WHEN** 现状下运行 `core/config` 测试
- **THEN** 两断言通过（八项键集逐字相同、八值枚举逐字相同），且镜像 `projects.items.properties` 与实现字段集一致（`root` / `language` / `depends_on` / `install` 四项在案）

#### Scenario: 软规则字段手工同步

- **WHEN** 增删 `projects.items.properties` 的 `language` / `depends_on` / `install` 而未动两断言
- **THEN** 两断言仍通过（软规则字段不设严于实现的机械锚），镜像与实现的一致性由本节的同步纪律、项目元素镜像断言与实现 review 承载；镜像内 description 只作提示文案（`depends_on` 不作强制约束断言，`install` 不写 `minLength`）

#### Scenario: 编辑器消费 URL 的落点与回填

- **WHEN** 读取 `.dev-team/config.json` 的 `$schema`，或核对该 change 的指针目标值
- **THEN** 目标 URL 尾路径为 `packages/desktop/src-tauri/crates/core/config/config.schema.json`，与仓库内现存镜像路径逐字同形
- **AND** 无指向插件 `bin/` 目录的 URL 在案；该文件内的两处指针 SHALL 由值级替换回填（改动限值级、行尾与其余字段字节零改），MUST NOT 为回填改动写保护内置规则语义

### Requirement: workspace_config 命令轨道

Rust 侧 SHALL 新增 `commands/config/` 命令轨道，提供 `workspace_config(root: String) -> Result<WorkspaceConfigReport, String>`：

- 命令体 SHALL 为三件事薄包装（参数转换 / 调用 / 错误映射），领域组装收在 `workspace_config_inner` 纯函数（`*_inner` app 层微形态先例，可不经 Tauri 运行时直接测试）；
- 语义委托 core/config crate 的 `load`，命令层零自有校验 / 默认值规则；
- 无效 root（缺失 / 不可读 / 非目录 / 空白）SHALL 返回 `Err(String)`（对齐 code_stats 裁定），MUST NOT panic、MUST NOT 静默空报告；config.json 缺失 SHALL NOT Err——报告内以标记表达（多数 workspace 常态，空态由前端呈现）；
- 命令 MUST NOT 注册 store 模型、MUST NOT 落库、MUST NOT 持有任何缓存（内存或磁盘）——每次调用完整重读重校验；
- DTO SHALL `specta::Type` + `serde(rename_all = "camelCase")` 出线，经既有 bindings 重导出管线生成 typed 包装，前端 MUST NOT 以裸 `invoke('workspace_config')` 调用；
- 命令形态沿用 sync 命令惯例；如需 async + `spawn_blocking` 由 design 定夺并记录理由。

#### Scenario: 薄包装结构证明

- **WHEN** 审查 `commands/config` 实现与测试
- **THEN** 命令体为参数转换 + `workspace_config_inner` 调用 + 错误映射三段，测试以 serde_json 对照证明命令与 inner 结果一致（不经 Tauri 运行时）

#### Scenario: 无效 root 走 reject

- **WHEN** 以不存在的 root 调用 `workspace_config`
- **THEN** 命令返回 `Err(String)`，前端收到错误字符串，进程无 panic

#### Scenario: 缺文件返回空态报告

- **WHEN** 以有效但无 config.json 的工作区根调用 `workspace_config`
- **THEN** 命令返回 `Ok` 报告且文件缺失标记在案（非错误），前端据此呈现空态

#### Scenario: 绑定出线与 typed 调用

- **WHEN** 执行 bindings 重导出并审查前端调用点
- **THEN** `bindings.ts` 含 `workspaceConfig` 包装与 `WorkspaceConfigReport` 系 camelCase 类型，前端经生成绑定调用，无裸字符串 invoke

#### Scenario: 不落库无缓存

- **WHEN** 审查 `commands/config`、store 注册模型与全链代码
- **THEN** store 无新注册模型，命令无 memo / 静态缓存 / 磁盘缓存，连续两次调用各自完整读取解析

### Requirement: 配置页呈现面

前端 SHALL 在侧栏「页面」组新增 [配置] 入口（`data-testid="nav-config"`），经路由 `/config` 承载（路由与 NavLink 契约见 desktop-page-routing）。配置页 SHALL 以**当前工作区根**为数据基准（同基础信息页，根为 sidebar 本地态不进 URL）；仅壳态可达：欢迎态（root 为 null）MUST NOT 渲染壳与该入口。

页面的交互形态 SHALL 为「**常驻 config 会话 + 配置呈现 + 应用**」：左栏常驻 `source = "config"` 的会话面板（契约归 `desktop-config-agent`「配置页常驻 config 会话面板」），右栏为配置呈现区与显式刷新入口。写回 SHALL 遵守**唯一入口**边界：

- 写回 `config.json` 的唯一入口 SHALL 为会话提案卡（`propose_config`）上的「应用」按钮 → `workspace_config_apply` 命令（契约归 `desktop-config-agent`「写面命令 `workspace_config_apply` 与写权边界」）；命令轨道 MUST NOT 提供第二个写回命令，页面 MUST NOT 提供编辑 / 保存 / 删除入口或内联 JSON 编辑器；
- **agent 零写权限**：`config.json` 的内置写保护语义不变（见 `desktop-write-protection`）；模型 MUST NOT 经工具面写该文件，apply 不经 agent 工具面（由用户点击触发）；
- **零 `InvalidValue` 门**：候选不合法时写面 `Err` 且文件零变化；合法写回后页面 SHALL 重取一次报告（`useWorkspaceConfig().refresh()`），新值就地呈现；
- **规范化明示**：可应用态 SHALL 明示「写回会规范化文件（未知子键、键序与格式会丢失 / 变化）」——用户在下笔前即知整份文件会被重排（字母序 + pretty 展开）。

呈现面 SHALL 分区：

- **基础配置**：`$schema` / `schema` / `context` / `static_analysis` / `projects`（逐 project 呈现 `root`；`language` / `depends_on` / `install` 已设时并列呈现，未设时标注「未设」——呈现面 MUST NOT 隐藏已配置值；空列表标注）/ `rules`；
- **tests 面板**：逐 suite 呈现 root / framework / cwd / config / includes / excludes / coverage 阈值（lines / branches / functions）/ mutation（cwd / score / ignore_patterns）；未设阈值 SHALL 标注「未设（默认 N）」以区分文件值与默认值；
- **write_protection 面板**：逐条 glob 规则与 reason；
- **未知字段**：passthrough 字段可见（呈现形态 design 定夺）；
- **diagnostics 警示区**：单列呈现违例项（哪项非法、哪些字段吃了默认），与正常配置区视觉可分。

config.json 不存在 SHALL 呈现空态而非错误；坏 JSON 与命令 reject SHALL 按「错误呈现双轨」inline 持久呈现（testid 承载、无 toast 顶替）。

#### Scenario: 分区渲染

- **WHEN** 对含 tests 两个 suite 与 write_protection 规则的 fixture 工作区完成解析
- **THEN** 基础配置、tests 面板（逐 suite 全字段）、write_protection 面板各自呈现对应内容，字段值与文件一致

#### Scenario: 未设阈值标注默认

- **WHEN** 某 suite 的 coverage 未设 lines
- **THEN** 该阈值呈现为「未设（默认 70）」类标注，与文件显式设值的呈现形态可区分

#### Scenario: diagnostics 警示区

- **WHEN** config.json 含非法字段（吃默认）或未知字段
- **THEN** 警示区逐项列出违例与默认值来源，passthrough 未知字段仍在配置区可见，页面不崩溃

#### Scenario: projects 语言 / 依赖 / 安装覆盖呈现

- **WHEN** fixture 的 `projects` 为 `[{root: "packages/desktop", language: "typescript"}, {root: "packages/desktop/src-tauri", depends_on: ["packages/desktop"], install: "corepack pnpm install --frozen-lockfile"}]`
- **THEN** 逐 project 行呈现 `root` 与其已设字段（首行呈现 `language`，次行呈现 `depends_on` 列表与 `install` 命令）；未设字段呈现「未设」标注而非空白；呈现分区本身零编辑控件（写回只经左栏提案卡的「应用」）

#### Scenario: 空态

- **WHEN** 工作区无 config.json
- **THEN** 页面呈现空态文案（非错误、无 error-note），说明该工作区未配置

#### Scenario: 错误态 inline 持久

- **WHEN** `workspace_config` reject 或报告携 JSON 语法非法情形
- **THEN** 页面 inline 持久呈现错误（testid 承载、不自动消失），无 toast 顶替

#### Scenario: 写权边界（唯一入口）

- **WHEN** 审查配置页组件、命令轨道与会话工具面
- **THEN** 写回唯一入口为提案卡「应用」→ `workspace_config_apply`；命令轨道无第二个写命令、页面无编辑 / 保存 / 删除入口；config 会话名字清单不含写工具，agent 无法写 `config.json`（内置写保护锁定在案）

#### Scenario: 应用成功后重取

- **WHEN** 用户在提案卡上点击「应用」且写面返回 `Ok`
- **THEN** 页面重取一次 `workspace_config`（新值就地呈现，diagnostics 与写后盘面一致），无非显式轮询、无自动重取叠加

#### Scenario: 写面失败零变化且可见

- **WHEN** 「应用」触发 `workspace_config_apply` 返回 `Err`（脏候选 / 写失败）
- **THEN** 页面 inline 持久呈现错误原因，`config.json` 内容与 mtime 逐字不变，该卡保持可重试

#### Scenario: 规范化明示

- **WHEN** 提案卡处于可应用态
- **THEN** 卡片呈「写回会规范化文件（未知子键、键序与格式会丢失 / 变化）」提示；提示 MUST NOT 被藏进 tooltip 或折叠区

#### Scenario: 切换工作区重取

- **WHEN** 用户在 `/config` 页点击 sidebar 另一 workspace 清单项
- **THEN** 页面以新根重新发起解析，旧根配置不再呈现

### Requirement: 显式刷新取数模型

取数 SHALL 收口在 `use-workspace-config` hook（`{ data, loading, error, refresh }` 形态），遵循显式刷新模型：进入页面发起一次解析；页面 SHALL 提供显式刷新入口（沿用 `disabled={loading}` 语义）。MUST NOT 引入轮询、文件 watch、事件订阅或任何缓存层；重复进入页面 SHALL 重新解析而非复用上一次结果。

#### Scenario: 显式刷新

- **WHEN** 用户点击刷新按钮
- **THEN** 重新发起一次完整解析，loading 期间刷新钮 disabled，无任何自动重取

#### Scenario: 无轮询无缓存

- **WHEN** 停留在配置页不操作
- **THEN** 无定时器重取、无 watch 订阅、无后台解析；离开再进入页面才产生下一次解析调用

### Requirement: 测试纪律与字面量隔离执法

测试 SHALL 只覆盖自研层：校验规则端口（枚举 / 值域 / 通配符禁令 / 字面量 / 默认值填充 / passthrough）、diagnostics 组装、命令薄包装、前端呈现与交互；MUST NOT 逐项断言 serde / serde_json 库自身的解析语义。

命名隔离执法 SHALL 扩展 `mod_test.rs` 扫描：产品源码 `.rs` 文件（排除 `*_test.rs`）含 `config.json` 文件名字面量即 panic，唯一例外 `foundation/src/layout/mod.rs`——与既有 `openspec` 目录名禁令并列执行（存在性 + 唯一性断言）。标识符与 DTO 命名沿用 desktop-crate-layout「代码命名隔离 openspec 字样」requirement（`WorkspaceConfig` 类命名，禁 `openspec_config` 类命名）。

desktop 前端 SHALL 维持全管线通过（`vp check --fix` / knip / `vp test`，`max-lines-per-function: 50` 与 data-testid 纪律不变），Rust 侧 `cargo test --workspace` 全绿。

#### Scenario: 扫描禁令生效

- **WHEN** 任一非 layout/mod.rs 的产品 `.rs` 源码引入 `config.json` 字面量并运行 Rust 测试
- **THEN** `mod_test` 隔离扫描 panic 指认违例文件；仅 layout/mod.rs 持有该字面量且断言其在场

#### Scenario: 测试边界

- **WHEN** 检索新增 Rust 与前端测试
- **THEN** 断言集中在自研校验端口、diagnostics 组装、命令包装与页面交互，无「serde 对某语法解析为某值」类库语义断言

#### Scenario: 管线通过

- **WHEN** 运行 `pnpm -C packages/desktop run client:check`、`run test` 与 `cargo test --workspace`
- **THEN** fmt / lint / knip / 测试全部通过，无新增豁免条目

### Requirement: 项目协议语义边界与消费点纪律

新增 `projects[].language` / `projects[].depends_on` 时 SHALL 同时立规，防「已声明、零消费」第三次重演（`context` / `rules` 为存量欠账）：

- **`depends_on` 是平级边，MUST NOT 充当架构模块层级来源**：A 依赖 B 只表达安装顺序与（将来的）影响面传播方向；架构模块的包含 / 父子关系唯一真相源为元素 FQN 最长前缀（`core/archi` 的 `OwnerIndex`）与模型声明纪律「子元素须先声明祖先」。第二真相源 MUST NOT 出现。
- **`language` 协议层不归一，消费侧归一单点**：协议只存原文（不 trim、不大小写 / 别名归一）；将来按语言分派 prompt / 静态检查 / 测试 SHALL 经**唯一归一入口**（`language_key` 类函数，落 `core/config` 导出）实现，MUST NOT 在各消费点各写一套映射。
- **新增字段须有消费点或显式标注为声明型**：配置字段的消费点 SHALL 在本 spec 可考；暂无工程消费者的新字段 SHALL 显式标注「声明型 + 计划消费者」，MUST NOT 以「先配起来，将来再说」形态沉默落盘。
- **写面不算逐字段消费者**：写面（`plan_apply_config` / `to_file_value`）SHALL 被视为**全字段透传**而非逐字段消费——它唯一的字段名清单是 `KNOWN_KEYS` 键集与三处文件面重命名表（`static_analysis` / `write_protection` / `depends_on`），MUST NOT 出现任何按字段的语义分支（值域校验归 `validate`、键集归 `KNOWN_KEYS`、保真度归 `desktop-config-agent`「文件面写入器」的 P1–P4 锚）。故写面不为字段消费点表新增「消费者」，而作为一行**全字段透传**登记在案。
- **字段消费点表**（本期口径，随实现同步）：`$schema` / `schema` → 纯展示（`schema` 恒 `spec-driven`）；`context` / `rules` → ∅ 零消费（**存量欠账**，本变更不改，登记在案）；`static_analysis` → `checks::static_check` 单条命令；`projects[].root` → create / promote bootstrap 项目锚点；`projects[].depends_on` → bootstrap **拓扑序安装**（唯一消费者，见 desktop-change-worktree「确定性依赖 bootstrap」）；`projects[].language` → **声明型**（计划消费者：按语言 prompt 附录 / 按语言检查分派，后续切片）；`tests[]` → testexec / mutation / aggregate；`write_protection.files[]` → agent protect 规则；**写面（`plan_apply_config` / `to_file_value`）→ 全字段透传（八键全写、按模板裁剪，无字段语义分支）**。

#### Scenario: 层级唯一真相源

- **WHEN** 审查架构模块层级判定与 `depends_on` 的全部消费点
- **THEN** 包含 / 父子关系判定只见 FQN 最长前缀与模型声明纪律，`depends_on` 只出现在安装顺序（与将来的影响面传播方向）；无任何「按 `depends_on` 推父子层级」的代码或契约

#### Scenario: 语言归一单点

- **WHEN** 审查 `projects[].language` 的读取点
- **THEN** 协议层（`assemble_project`）无 trim / 大小写 / 别名转换；消费侧语言归一经唯一入口函数，各消费点无第二套映射

#### Scenario: 声明型字段在案

- **WHEN** 审查 `projects[].language` 的工程消费者
- **THEN** 本 spec 显式标注其为声明型字段并列出计划消费者；MUST NOT 声称本期已有运行时效果（本期唯一活消费者是 `depends_on` → 拓扑序安装）

#### Scenario: 消费点表可考

- **WHEN** 将字段消费点表与 `KNOWN_KEYS` 八项键集、`ProjectConfig` 字段集逐项对位
- **THEN** 每个字段都有消费点或「声明型」标注，无未登记字段；`context` / `rules` 的零消费欠账在案；写面作为「全字段透传」一行登记在案

#### Scenario: 写面零字段语义分支

- **WHEN** 审查写面实现（`plan_apply_config` / `to_file_value`）的字段名出现面
- **THEN** 字段名清单只有 `KNOWN_KEYS` 键集与三处重命名表（`static_analysis` / `write_protection` / `depends_on`），零按字段的值域判断、零「某字段特殊处理」分支；字段值域校验只由 `validate` 承担

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/config/`（新 crate，裸名 `config`） | 配置读取 + 校验 + 默认值（核心功能，未来模块唯一配置出口） | `load(root) -> ConfigReport { config, diagnostics }`；依赖仅 foundation + serde / serde_json / specta；禁 Tauri；校验以本 spec 与 crate 实现为权威（CLI zod 对偶已删）、吞错不复刻；config 输出永远合法 |
| `crates/core/config/config.schema.json`（新） | 机器可读 schema 镜像 | 迁入前逐字副本；手工维护；不参与 tauri bundle；只由 `*_test.rs` 读取；顶层 `properties` 键集与 `tests.items.properties.framework.enum` 为双断言锚点 |
| `crates/core/config/src/lib.rs` | 校验权威实现 | `KNOWN_KEYS[8]`（含 `projects`）与 `TestFramework` 八值为权威源；常量注释去掉「CLI zod / `defaults.ts` 对齐」措辞（语义零改） |
| `crates/core/config/src/lib_test.rs` | 一致性守护 | 新增两断言（键集 / 枚举）读 crate 内镜像；不新增生产导出 |
| `.dev-team/config.json` | 仓库面配置（写保护内置锁定面） | `$schema` 改指 `packages/desktop/src-tauri/crates/core/config/config.schema.json` 的 raw URL；回填 SHALL 为值级替换（逐值清单 + 复核命令，见 `repo-surface-scope`），MUST NOT 为回填改动内置锁定语义；`write_protection` 见 desktop-write-protection |
| `WorkspaceConfigReport` / `WorkspaceConfig` / diagnostics（DTO） | 出线数据面 | `specta::Type` + camelCase；信封 `config + diagnostics`；字段级形状与 diagnostics 粒度 design 定夺 |
| `foundation::layout`（常量组 + config_path） | config.json 路径唯一触点 | 常量组与 `config_path` 契约见 workspace-layout-resolution 增量 |
| `packages/desktop/src-tauri/src/commands/config/`（新轨道） | 配置解析命令轨道 | `workspace_config(root) -> Result<WorkspaceConfigReport, String>` 薄包装（三件事）；`workspace_config_inner` 纯函数；无效 root Err、缺文件空态标记；不落库无缓存 |
| `packages/desktop/src-tauri/src/bindings.rs` | 命令注册 | `collect_commands!` 增 `workspace_config`；bindings 重导出管线不变 |
| `packages/desktop/src/views/config/`（新） | 配置页视图域 | `config-view.tsx` + 分区组件（基础 / tests / write_protection / 未知字段 / diagnostics 警示）+ 空态与 inline 错误；呈现面零编辑控件（写回经左栏提案卡「应用」） |
| `packages/desktop/src/views/config/hooks/use-workspace-config.ts`（新） | 取数收口 hook | `{ data, loading, error, refresh }` 形态；显式刷新模型；失败 inline |
| `packages/desktop/src/routes.tsx` + `src/components/app-sidebar.tsx` | 路由与入口 | `/config` 路由项；「页面」组 [配置] NavLink，`data-testid="nav-config"`，active 由 URL 派生 |
| `mod_test.rs` 隔离扫描（扩展） | 字面量执法 | `openspec` 与 `config.json` 双禁令；产品源码全扫（排除 `*_test.rs`）；唯一触点 layout/mod.rs |

### 模块增量：`projects` 项目协议扩展（project-config-protocol-extension）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 类型 | 职责 / 契约 |
|------|------|-------------|
| `crates/core/config/src/lib.rs` | Function / API | `ProjectConfig` 增 `language: Option<String>` / `depends_on: Option<Vec<String>>`（`specta::Type` + camelCase 出线）；`assemble_project` 追加两字段处置（`opt_string` / `opt_string_list`，均不参与元素去留）；`KNOWN_KEYS` 零改动（`projects` 已在列） |
| `crates/core/config/config.schema.json` | API（编辑器消费） | `projects.items.properties` 增 `language`（`type: string` + description）/ `depends_on`（`array<string>` + 「值宜为某个 `projects[].root`」提示文案）；两断言锚点零改动 |
| `crates/core/config/src/lib_test.rs` | 测试 | 两字段矩阵（缺失零诊断 / 合法原样 / 类型违例落 `None` + `InvalidValue` / 元素仍在案）、自洽不变量锚、镜像 `projects.items.properties` 三项在案断言 |
| `packages/desktop/src/types/generated/bindings.ts` | API（生成物） | 经 `bindings:export` 再生成：`ProjectConfig` 携 `language` / `dependsOn` 可空；MUST NOT 手改 |
| `packages/desktop/src/views/config/components/basic-config-section.tsx` | Component | `ProjectsGroup` 逐项目呈现 `root` + 已设的 `language` / `depends_on`（未设标注「未设」）；只读，无编辑控件 |
| `packages/desktop/src/views/config/components/basic-config-section.test.tsx` | 测试 | 呈现断言（已设字段可见 / 未设标注 / 只读无控件） |

### 模块增量：config 会话写面与呈现面改判（config-agent-session）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 类型 | 职责 / 契约 |
|------|------|-------------|
| `packages/desktop/src-tauri/src/commands/config/mod.rs` | API | `workspace_config_apply(root: String, candidate: serde_json::Value) -> Result<WorkspaceConfigReport, String>`：check root → `plan_apply_config`（零 `InvalidValue` 门）→ `write_atomic` → 重读返回；入参为 file-face `Value`（出线 `unknown`）；不落库、无缓存；写面契约细则归 `desktop-config-agent` |
| `packages/desktop/src-tauri/crates/core/config/src/lib.rs` | Function | `validate` / `to_file_value` / `plan_apply_config` / `known_keys` / `TestFramework::ALL` / `as_str`（纯函数、零 IO；`config.json` 字面量禁令照旧，路径经 `foundation::layout::config_path`） |
| `packages/desktop/src-tauri/src/commands/mod.rs` | API（登记） | `all_commands!` 增 `workspace_config_apply`（`commands/config` 轨道）与 `list_config_chat_sessions`（`commands/exec` 轨道） |
| `packages/desktop/src/views/config/config-view.tsx` | Component | 单列 → 横向分栏：左栏常驻 config 会话面板（`desktop-config-agent`），右栏既有分区 + `config-refresh`；应用成功经 `useWorkspaceConfig().refresh()` 重取 |
| `packages/desktop/src/types/generated/bindings.ts` / `bindings.zod.ts` | API（生成物） | 经 `bindings:export` 再生成：`workspaceConfigApply`（`candidate` 出线 `unknown`）、`listConfigChatSessions`；MUST NOT 手改 |

### 模块增量：项目根相对基准改执行根（worktree-subdir-exec-root）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Function / API / CLI / Component） |
|------|------|------|
| `crates/core/config/config.schema.json`（`projects.description` / `projects.items.properties.root.description`） | 编辑器直读镜像 | 描述文案「相对 worktree 根」→「相对执行根」；键集、类型、值域、`default` 与两处断言锚点零改动（须与实现同 commit） |
| `crates/core/config/src/lib.rs`（`is_valid_project_root` 注释） | 拒绝理由留痕 | 注释理由「逃出 worktree」→「逃出执行根」；谓词（非空白 / 非绝对 / 无 `..` / 无 `:` / 无 glob）逐字不变，`KNOWN_KEYS` / `TestFramework` / `validate` 零改动 |
| `crates/core/workflow/src/write/create.rs`（`BootstrapProject.root` 文档 / `bootstrap_project` 警告文案） | 消费侧口径 | 文档与警告文案「相对 worktree 根」「在 worktree 内不存在」→「相对执行根」「在执行根内不存在」；遍历与安装语义零改动（见 desktop-change-worktree「确定性依赖 bootstrap」） |
| `crates/core/config/src/lib_test.rs` | 测试 | 描述文案不参与一致性断言（零断言改动）；`projects` 字段矩阵零改动 |
