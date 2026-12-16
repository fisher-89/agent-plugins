# desktop-change-create Specification

## Purpose

desktop 桌面端补充"新建变更"入口：用户在变更清单页输入 change 名称与最初目标（goal），经 core/workflow 写面 `create` 操作在进程内创建 change 目录（explore.md）并在 workspace 库建档（`ChangeRecord`）；goal 原文写入 explore.md，经既有 proposal 相位交接通道进入工作流。MUST NOT 产出 workflow.json（双向墙），禁止 CLI 子进程。

## Requirements

### Requirement: 写面 create 操作进程内创建 change

`core/workflow` 写面 `create` 操作 SHALL 创建 change 域并在同一次创建语义内分配 worktree（生命周期与落位细则见 desktop-change-worktree）：① 在 workspace 库建档（`ChangeRecord`：`id`（本次铸出的稳定唯一身份锚，UUID 形态——铸出点由 design 定稿）、`name` / `title`（人类可读标题，恒非空——`title` 入参空白时回退 `name`）/ workflow_type=入参（合法值 = `phase_table` 命中：`requirement` | `test-only`；非法值显式拒绝）/ created_at / status=active / worktree=本次分配的绝对路径（git 落位目录 host）/ exec_root=本次执行根（`rel` 非空时 = `worktree/<rel>`；根 workspace MUST NOT 写该列，见 desktop-change-worktree「子目录 workspace 的执行根对齐」）/ base_commit=创建基线）；② 以主仓 HEAD 为基线 `git worktree add` 落位于 git 根同级 `_worktrees/<仓库目录名>/`（落位与 branch `change/<name>` 仍 name 化）并建 branch `change/<name>`；③ 在**执行根**内创建 `openspec/changes/<name>/` 目录树（含父树，`create_dir_all` 语义）并写出 `explore.md`（goal 原文；`rel = ""` 时执行根即 worktree 根）；④ 执行确定性 bootstrap（扫描与安装锚 = 执行根）与脏仓探测、收集警告。四段 SHALL 构成一次创建语义（分段顺序与失败补偿边界由 design 定稿；MUST NOT 出现「目录在而记录缺」的可用性破口：建档先行的补偿语义保持，worktree 段失败的回收边界由 design 定稿，bootstrap 段失败 MUST NOT 回滚）。MUST NOT 产出 workflow.json。该操作 SHALL 为进程内同步调用（MUST NOT 引入 tokio / async runtime，沿写面 sync 纪律；落库与 worktree / bootstrap 执行均经 port 缝由壳层装配实现，core/workflow 零 infra 依赖、零进程 spawn），SHALL 经 `Layout` 取全部磁盘路径（MUST NOT 自拼 `openspec` 目录名字面量）。前置校验 SHALL 在任何写 IO 之前完成且拒绝面零副作用：名称 kebab-case + 长度、goal 非空白、`workflow_type` 合法值（`phase_table` 命中）、冲突检查（主仓 active 目录已存在或 db 已有同名 **active** 记录——name 无唯一约束，冲突判定为显式扫描查重，归档同名不拒）、git 可用性（git 不可发现或主仓非 git 仓）、branch `change/<name>` 已存在、worktree 目标目录已存在、**active 建档数上限**（db `status=active` 存量记录数 ≥ 5 时拒绝——上限 5 为硬编码定值，MUST NOT 进 `config.json`，对齐 `FEEDBACK_LOOP_LIMIT` 先例；错误文案 SHALL 含当前计数与上限并引导「归档或手动清理」）、**子目录跟踪判据**（workspace root 为 git 仓库子目录时，其相对偏移须在 `HEAD` 中在案——`rel = ""` 恒命中且 MUST NOT 新增 git spawn；缺失形态（未跟踪 / `HEAD` 已删 / 被 gitignore）显式拒绝并给跟踪引导，见 desktop-change-worktree「子目录 workspace 的执行根对齐」）、**worktree 磁盘实占保底门槛**（`_worktrees/<仓库目录名>/` 子树直属目录数 > 7 时拒绝——门槛 = 上限 5 + 冗余 2，db 与磁盘漂移（孤儿 worktree / 手动残留不占 active 额度但占磁盘）防线；错误文案 SHALL 含当前目录数、门槛与 worktree 落位根绝对路径，并以**双源**引导（`git worktree list` 对账 + 直接检查该落位根下的子目录；已注销孤儿不在 git 登记面——`list` 不显示、`prune` 无事可做，单源指引会让用户无从自救）。自愈不归本门槛（回收单点自带 OS 层兜底，见 desktop-change-worktree「worktree 回收两段式」），本门槛仅为失控防线）。两道上限检查为前置第八 / 九道，子目录跟踪判据为**第十道**（位置 MUST 在 `git worktree add` 与建档之前），拒绝面零 worktree、零建档、零目录、零 branch 触碰。`git worktree add` 成功后 SHALL 断言执行根目录在场（后置断言），缺席即走既有补偿链（回收 host + branch + 建档）后 `Err`。既有写面操作（`phase_next` / `phase_start` / `phase_log` / `backtrack` / `archive`）语义 MUST NOT 因新增语义改变（寻址参数随全库换锚改 change id，见 desktop-change-state-store）；写触点收口为 change 域目录内产物文件、workspace 库 change 状态与 worktree 建域三面，MUST NOT 泛化为任意 workspace 写通道。

#### Scenario: 空白树上创建成功并分配 worktree

- **WHEN** 对无 `changes` 目录树的 git 仓 workspace 以合法名称、goal 与 `workflow_type="requirement"` 调用写面 `create`（title 传空白）
- **THEN** worktree 落位于 `<git 根父目录>/_worktrees/<git 根目录名>/<name>` 且基线为主仓 HEAD，执行根内（根 workspace 下即 worktree 根）`changes_root/<name>/explore.md` 存在且内容为 goal 原文（UTF-8，无附加结构包装），db 出现 `ChangeRecord`（id 铸出在案、`title` 回退 = name、`workflow_type="requirement"`、status=active、created_at、worktree、base_commit）
- **AND** worktree 目录内无 workflow.json，`eval.json` 与 `.openspec.yaml` 不存在；主仓 active 树不含该目录

#### Scenario: test-only 建档落类型

- **WHEN** 以 `workflow_type="test-only"` 调用写面 `create`
- **THEN** `ChangeRecord.workflow_type = "test-only"`，随后 `phase_table("test-only")` 返回 `Some`（六相位表）；详情 / 发起面按 test-only 分派

#### Scenario: 非法 workflow_type 被拒绝

- **WHEN** 以 `workflow_type="bug-fix"`（或空白）调用写面 `create`
- **THEN** 返回显式错误（合法值引导），零建档、零目录、零 worktree / branch

#### Scenario: 新建 change 立即可见可发起

- **WHEN** 写面 `create` 成功后立即调用列表 / 详情查询（以返回的 id 寻址）与 `change_flow_start` 前置校验
- **THEN** 该 change 以 db 建档条目出现在清单（active 组，携 id、title）、详情可达（工件经 worktree 路径解析）、发起校验通过（已建档且其 workflow_type 相位表在位）

#### Scenario: id 铸出且不复用

- **WHEN** 建档 change（或删除 / 归档其记录后）以同名再次 create
- **THEN** 新记录 id 与既往记录 id 相异（id 为一次性铸出、不复用），CreateOutcome.id 与库内记录逐字一致

#### Scenario: 已存在同名 active change 被拒绝且零副作用

- **WHEN** 主仓 `changes_root/<name>/` 已存在（或 db 已有同名 active `ChangeRecord`）时调用写面 `create`
- **THEN** 返回显式错误（错误信息含该目录路径或记录名）
- **AND** 既有目录内文件内容与结构零变化、既有 db 记录零改写、无新记录产生、零 worktree / branch 产生

#### Scenario: git 与 worktree 冲突面被拒绝

- **WHEN** 分别以 git 不可发现、主仓非 git 仓、branch `change/<name>` 已存在、worktree 目标目录已存在四种情形调用写面 `create`
- **THEN** 每次均返回显式 `Err`（含引导或冲突对象），零建档、零目录、零 worktree / branch

#### Scenario: goal 空白被拒绝

- **WHEN** 以空白（空串或全空白字符）goal 调用写面 `create`
- **THEN** 返回显式错误，目标目录与 db 记录均不产生

#### Scenario: title 回退与显式继承

- **WHEN** 手动路径以空白 title 调用写面 `create`，promote 路径以 explore.title（如「API 重试调研」）调用写面 `create`
- **THEN** 手动路径 `ChangeRecord.title` 回退 = name；promote 路径 `ChangeRecord.title` 为「API 重试调研」，两者均非空

#### Scenario: 子目录未跟踪即拒绝且零副作用

- **WHEN** workspace root 为 git 仓库子目录且该子目录在 `HEAD` 中不存在（未跟踪 / 已删除 / 被 ignore）时调用写面 `create`
- **THEN** 返回显式 `Err`（文案含相对偏移、成因与跟踪引导）；零建档、零目录、零 worktree、零 branch；主仓 `git status` 与 `git worktree list` 零变化

#### Scenario: sync 与 port 缝纪律保持

- **WHEN** 审查写面 `create` 的依赖与签名
- **THEN** 无 tokio / async runtime 依赖、函数为同步签名、crate 依赖零 infra/store 零 infra/vcs（落库与 worktree / bootstrap 执行均经 port 缝）、无 Tauri 相关依赖

#### Scenario: active 建档数超限被拒绝

- **WHEN** db 已有 5 条 `status=active` 记录时以合法名称与 goal 调用写面 `create`
- **THEN** 返回显式 `Err`（文案含当前 active 计数 5 与上限 5、引导「归档或手动清理」），零建档、零目录、零 worktree / branch；4 条时第 5 个创建成功；archived 记录不计入计数

#### Scenario: worktree 磁盘实占超门槛被拒绝

- **WHEN** `_worktrees/<仓库目录名>/` 子树直属目录数已达 8（如 3 个 active change 的 worktree + 5 个孤儿 / 手动残留）时调用写面 `create`
- **THEN** 返回显式 `Err`（文案含当前目录数 8、门槛 7、worktree 落位根绝对路径，并以双源引导——`git worktree list` 对账 + 直接检查该落位根下的子目录），零建档、零目录、零 worktree / branch；目录数 ≤ 7 时照常创建

#### Scenario: 上限硬编码不进配置

- **WHEN** 审查 `config.json` schema 与写面常量面
- **THEN** 上限 5 与门槛 7（= 5 + 2 派生）为源码常量单点，`config.json` / config schema 中不存在承载上限的键（`projects` 键只承载项目锚点声明——`root` / `language` / `depends_on` 三项，见 desktop-workspace-config 与 desktop-change-worktree，不承载上限）

### Requirement: 名称与入参校验

写面 `create` SHALL 对名称做权威校验：匹配 kebab-case 正则 `^[a-z][a-z0-9]*(-[a-z0-9]+)*$`、长度 ≤ 128 字符、且 MUST NOT 为 Windows 保留设备名（`nul` / `con` / `prn` / `aux` / `com1`..`com9` / `lpt0`..`lpt9`，大小写不敏感；`CONIN$` / `CONOUT$` 因 kebab-case 字符集本就不接受）；任一不满足 SHALL 显式失败且不产生任何目录或文件。前端 SHALL 做同口径本地校验：名称不合法（含保留设备名）或 goal 为空白时 SHALL 禁用提交且不发起 invoke。错误信息 SHALL 抵达调用方（含失败原因），MUST NOT 静默降级。

#### Scenario: 非法名称被写面拒绝

- **WHEN** 分别以 `"My Feature"`（大写与空格）、`"my_new_feature"`（下划线）、`"a".repeat(129)`（超长）调用写面 `create`
- **THEN** 每次均返回显式错误（kebab-case 或长度原因），目标目录与文件零产生

#### Scenario: Windows 保留设备名被拒绝

- **WHEN** 分别以 `"nul"`、`"lpt0"` 调用写面 `create`
- **THEN** 每次均返回显式错误（文案含「保留设备名」），目标目录、db 记录与 worktree 零产生
- **AND** 前端输入 `"nul"` 时提交按钮不可用、未发起 invoke

#### Scenario: 前端本地校验拦截

- **WHEN** 用户在新建对话框输入不合法名称（或清空 goal）后尝试提交
- **THEN** 提交按钮不可用，未发起任何 invoke 调用；名称合法且 goal 非空白后按钮可用

### Requirement: create_change IPC 命令面

desktop-app 命令层 SHALL 提供 `create_change` 命令（落位 `commands/changes/` 命令组；该组同组承载 change 域读命令 `list_changes` / `get_change_detail` / `read_artifact`，见 desktop-app-shell「Tauri command 轨道组织」）：三件事纪律薄包装（参数转换 → 调写面 `create` → 错误映射），blank root 显式 `Err`，返回 `Result<T, String>`；入参含 `onEvent: Channel<CreateProgressEvent>`（每项子任务开始前发一拍 `{ step }`，供前端进度层实时列出子任务）。返回 DTO SHALL 为 `CreateOutcome`：`id`（本次铸出的 change 身份锚——前端以 `/changes/<id>` 进入详情）、`name`、`created`、`worktree`（本次分配的 worktree 绝对路径——git 落位目录）、`execRoot`（本次执行根；根 workspace / legacy 形态 → `null`）、`warnings`（警告清单：脏仓引导 / bootstrap 结果 / 未知管理器注记等，干净且顺利时为空）——主仓 openspec 目录树路径知识仍 MUST NOT 下沉前端；`worktree` 与 `execRoot` 为**刻意出线的两列**（前者供 review / 手动 commit / merge 可达性，后者指向用户实际编辑的工作面，见 desktop-change-worktree「worktree 路径 UI 可见性」），两者 MUST NOT 互相顶替。手动新建路径 SHALL 在命令层以 `title = name` 调写面 `create`（IPC 签名为五参 `(on_event, root, name, goal, workflow_type)`，title 不加输入框，workflow_type 自类型选择器——默认 requirement）；promote 路径经 `create_change_with` 泛型缝显式传 `explore.title` 与 workflow_type。命令 SHALL 经 `#[specta::specta]` 出线并登记入 `all_commands!`，TS bindings 随既有管线重导出（过期由提交前人工核对）；`CreateOutcome` 字段演进 SHALL 走 golden 显式重写流程（wire contract 冻结约束）。

#### Scenario: 命令注册与类型出线

- **WHEN** 审查 specta builder 组装与生成 bindings
- **THEN** `create_change` 在 `all_commands!` 清单与 bindings 中均有对应 typed 包装（五参，含 `onEvent` Channel），参数与返回类型受编译期校验

#### Scenario: blank root 显式失败

- **WHEN** 以空白 root 调用 `create_change`
- **THEN** 返回 `Err`（写无空结果语义），不进入写面链路

#### Scenario: 返回 DTO 字段集

- **WHEN** 审查 `create_change` 返回类型的字段集
- **THEN** 恰为 `id` / `name` / `created` / `worktree` / `execRoot` / `warnings` 六字段（title 与 workflow_type 不进 CreateOutcome，经详情 / 清单出线），无主仓 openspec 目录树路径字段；根 workspace 的 `execRoot` 为 `null`

#### Scenario: 警告抵达前端

- **WHEN** 以脏主仓（或 bootstrap 失败夹具）调用 `create_change` 成功
- **THEN** 返回 DTO 的 `warnings` 含对应警告文案；前端以 warning toast 呈现（title 含变更名、body 为警告逐条换行拼接）并照常导航详情，同时经前端反馈轨落库通知

#### Scenario: workflow_type 透传

- **WHEN** 以 `workflow_type="test-only"` 调用 `create_change`
- **THEN** 命令层经 `create_change_with` 把 `"test-only"` 透传写面 `create`，铸出 change 的 `workflow_type = "test-only"`；非法值写面拒绝、命令层原样回传 `Err`

### Requirement: goal 经 explore.md 进入工作流

写面 `create` SHALL 将 goal 原文写入 `changes_root/<name>/explore.md`（UTF-8，free-form，MUST NOT 添加章节等结构假设），作为该变更的最初目标载体。goal 进入工作流 SHALL 仅依赖既有机制：proposal 相位 executor prompt 的 explore 交接行（相位表既有文本）指引 proposal-planner 将 explore.md 作为 free-form explore context 读取——相位表与 prompt 模板 MUST NOT 为 goal 新增占位符或改写，workflow.json MUST NOT 为 goal 新增字段。explore.md SHALL 经 markdown-doc 产物插件收录，在 change 详情产物清单中以「探索」条目可见。

#### Scenario: proposal 相位既有通道消费 goal

- **WHEN** 审查相位表 proposal 相位 executor prompt 与新建 change 的 explore.md
- **THEN** prompt 含既有交接行（指引读取 `changes/<change>/explore.md`，文本零改动），explore.md 内容即 goal 原文，goal 无需任何模板或 schema 变更即达 proposal-planner

#### Scenario: goal 在详情页可见

- **WHEN** 新建 change 后打开其详情页产物清单
- **THEN** explore.md 以「探索」条目在列（markdown-doc 插件既有收录规则），可经信封读取渲染

### Requirement: 清单页新建入口

变更清单页 SHALL 提供新建变更入口：toggle 展开新建对话框（沿 explore-create-dialog 先例），对话框含名称输入（kebab-case 提示）与 goal 多行输入，均必填；提交调用 `create_change`，成功后回调父层刷新清单并导航 `/changes/<id>`（以返回 DTO 的 id 为路由参数）；`CreateOutcome.warnings` 非空 SHALL 以 warning toast 呈现（warning-only：不阻断导航，弹窗关闭后仍可见），为空则静默；后端错误 SHALL 行内呈现（break-all 错误块）。提交在飞期间 SHALL 呈现桌面级阻塞进度层（固定遮罩 + 含变更名的文案 + 后端经 `onEvent` Channel 送达的子任务进度清单，逐项列出具体子任务，如「校验参数与环境」「创建 worktree」「安装依赖」），弹窗输入与页脚按钮 SHALL 禁用，X / 取消 / 遮罩 / Esc SHALL 均不可关窗，全桌面不可操作；成功或失败后进度层 SHALL 退场（失败仍留窗行内呈现错误）。测试挂钩 SHALL 使用 data-testid（沿用既有命名风格），MUST NOT 以样式类名作查询挂钩。

#### Scenario: 创建成功流转

- **WHEN** 用户在对话框输入合法名称与 goal 并提交成功
- **THEN** 清单刷新且新 change 出现在进行中分组（携其 id），URL 导航至 `/changes/<id>` 进入详情

#### Scenario: 错误行内呈现

- **WHEN** 提交因名称冲突等原因失败
- **THEN** 对话框行内呈现后端错误信息，清单与路由不变化，用户可修改后重试

#### Scenario: 提交在飞不可操作

- **WHEN** 用户提交合法表单且 `create_change` 尚未返回
- **THEN** 桌面级进度层在场并逐项呈现后端送达的子任务（末项进行中、前项已完成），名称 / goal / 类型与页脚按钮禁用，X / 取消 / 遮罩 / Esc 均不关窗；成功或失败后进度层退场（失败留窗行内呈现错误，成功关窗导航 `/changes/<id>`）

### Requirement: V1 范围与边界留痕

以下边界 SHALL 作为 V1 显式限制留痕（后续变更偿还，不由实现隐式吸收）：

1. **工作流类型入参暴露 requirement / test-only**：`workflow_type` 入参仅接受 `phase_table` 命中的两值；bug-fix 等类型随其相位表变更一起开放；
2. **名称用户输入**：不由 agent 从 goal 派生名称（异步、成本高）；agent 派生留作后续增强；
3. **仅拒 active 冲突**：只拒同名 active，归档树同名不拒绝（清单以代际徽标区分）——判据即本 spec 的 `create` 前置规则，MUST NOT 以对偶实现（旧 `createChange`）的 parity 作为依据；
4. **创建后不自动发起 run**：run 由用户在详情 / flow 视图显式触发；
5. **goal 无桌面编辑入口**：详情只读渲染；goal 修正走既有文件手改或后续变更；

#### Scenario: 边界留痕可考

- **WHEN** 查阅本 spec
- **THEN** 五条边界均可考，后续变更无需重新论证是否知情

### Requirement: 版本交付

本变更 SHALL 将 `packages/desktop/package.json` 的 `version` 由 `0.4.0` 升级为 `0.4.1`（用户可见新功能；`src-tauri/tauri.conf.json` 经 `../package.json` 自动跟随，`src-tauri/Cargo.toml` 版本不随动）。

#### Scenario: 版本号升级

- **WHEN** 本变更实现完成
- **THEN** `packages/desktop/package.json` version 为 0.4.1，`src-tauri/Cargo.toml` 版本不随动

### Requirement: 新建类型选择器

变更清单页新建对话框 SHALL 提供工作流类型选择器（普通 select，内联实现，MUST NOT 抽共享组件）：选项为 `requirement`（默认）与 `test-only` 两字面值；提交 SHALL 以五参 `createChange(onEvent, root, name, goal, workflowType)` 调命令。类型选择器 SHALL 为必选（恒有默认值 requirement），后端 `phase_table` 仍为合法值唯一权威（前端零第二份值表）。测试挂钩 SHALL 使用 data-testid，MUST NOT 以样式类名作查询挂钩。

#### Scenario: 默认 requirement 与提交参数

- **WHEN** 用户不选类型直接以合法名称与 goal 提交
- **THEN** `createChange` 携 `workflowType="requirement"` 与进度 Channel，创建成功进入详情

#### Scenario: 选 test-only 提交

- **WHEN** 用户选择 `test-only` 后提交
- **THEN** `createChange` 携 `workflowType="test-only"`，创建成功 change 详情按 test-only 出线（6 列）

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `packages/desktop/src-tauri/crates/core/workflow/src/write/create.rs` | change 创建域操作 | kebab-case（`^[a-z][a-z0-9]*(-[a-z0-9]+)*$`、≤128）+ goal 非空白校验；目录 + explore.md（goal 原文）+ db 建档三合一；无 workflow.json 产出；`create` 铸出 uuid 形态 id 入建档载荷（铸出点 design 定稿）；前置冲突查重仍按 name（仅拒同名 active；无唯一索引依赖）；worktree / branch / 目录树仍 name 化；sync、零 Tauri、落库经 port 缝 |
| `packages/desktop/src-tauri/crates/infra/store/src/store.rs`（建档半边） | id 主键写入 | `create_change_record` 主键 id（同名不构成主键冲突）；同名 active 拒绝由写面前置扫描承担 |
| `packages/desktop/src-tauri/crates/core/workflow/src/write/mod.rs` | 写面导出面 | 追加导出 `create`（入参 `&Layout` / name / goal；签名与返回 DTO 形状 design 定稿）；既有四操作导出不变 |
| `packages/desktop/src-tauri/src/commands/changes/mod.rs` | `create_change` 出线 | `CreateOutcome` 增 `id`（五字段）；三件事薄包装；blank root → `Err`；错误映射 / 三件事纪律不变；`#[specta::specta]` |
| `packages/desktop/src-tauri/src/commands/mod.rs` | 单一登记面 | `all_commands!` 追加 `create_change` |
| `packages/desktop/src/types/generated/bindings.ts` | 类型跟随 | `createChange` 返回 `CreateOutcome.id` 再生成；生成物随前置重导出更新，过期由提交前人工核对 |
| `packages/desktop/src/views/changes/components/change-create-dialog.test.tsx` 同目录 `change-create-dialog.tsx` | 新建对话框 | 名称（kebab-case 本地校验）+ goal 必填；错误行内呈现；成功回调刷新 + 导航 |
| `packages/desktop/src/views/changes/components/change-create-dialog.tsx` + `change-list-view.tsx` | 成功流转 id 化 | 成功回调以 `outcome.id` 导航 `/changes/<id>`；`warnings` 非空经 `lib/notify` warning toast 呈现；对话框字段与错误行内呈现不变 |
| `packages/desktop/package.json` | 版本交付 | 0.4.0 → 0.4.1；`src-tauri/Cargo.toml` 不随动 |
| `crates/core/workflow/src/write/create.rs` 内 workflow.json 初始文档写出段 | **（退役）** | 初始 workflow.json 写出职责随载体退役删除（`persist.rs` raw Value 保形改写退役见 desktop-workflow-write-face） |
| `crates/core/workflow/src/write/create.rs`（前置八 / 九道，新） | 上限两道执法 | 前置⑧ active 计数（store 读 `list_change_records` 过滤 `status=active`）；前置⑨ `_worktrees/<仓库目录名>/` 直属目录数（fs 扫描，worktree 落位父锚经 `WorktreePort::worktree_root` 派生）；上限常量驻 create 私有（沿 `BOOTSTRAP_LOCKFILE_COMMANDS` / `FEEDBACK_LOOP_LIMIT` 先例，命名 design 定稿）；文案含计数 / 上限 / 引导 |
| `crates/core/workflow/src/write/create_test.rs` | 拒绝面覆盖 | 第 6 active 拒、8 目录拒、4 active / 7 目录边界通过、文案断言、拒绝面零副作用（⑧ 前拒绝零 vcs 调用；⑨ 门槛道仅落位派生一次） |

### 模块增量：worktree 门槛双源文案与补偿残留（worktree-remove-orphan-defect）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Function / API / CLI / Component） |
|------|------|------|
| `crates/core/workflow/src/write/create.rs`（前置⑨ 文案） | worktree 磁盘保底门槛的拒绝面 | `Err` 文案含当前目录数、门槛（上限 5 + 冗余 2 = 7）与 worktree 落位根绝对路径，并以**双源**引导（`git worktree list` 对账 + 直接检查该落位根下的子目录——已注销孤儿不在 git 登记面）；判据与常量零改动（仍是失控防线，非自愈手段） |
| `crates/core/workflow/src/write/create.rs`（`compensate_add_failure` / `compensate_tree_failure`） | 建域失败残留呈现 | 残留指引与前置⑨ 同形态（双源 + 「直接删除该子目录」可执行动作）；`git worktree remove --force <path>` 单源指引退役；branch 侧 `git branch -D <branch>` 保留；补偿链次序（`remove_worktree` → `delete_branch` → 删建档）与`residuals` 拼形零改动 |
| `crates/infra/vcs/src/git.rs`（`remove_worktree`） | 补偿面回收实现 | 两段式（见 desktop-change-worktree「worktree 回收两段式」）；目录缺席 `Ok` 使「add 失败且目录未生成」不再产出假残留告警 |
| `crates/core/workflow/src/write/create_test.rs` | 门槛与补偿文案覆盖 | 前置⑨ 断言增落位根路径与「直接检查」措辞（保留 `git worktree list` 锚）；补偿残留断言改为双源形态、断言不含单源 `git worktree remove --force` 指引；拒绝面零副作用断言零改动 |
| `packages/desktop/package.json` | 版本交付 | 落地时 `HEAD` 现值 + 1 patch（现值 0.6.42 → 0.6.43）；`src-tauri/Cargo.toml` 不随动 |

### 模块增量：`projects` 键承载面措辞订正（project-config-protocol-extension）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 类型 | 职责 / 契约 |
|------|------|-------------|
| （零实现触点） | 边界改写 | 本 delta 只订正「`projects` 键承载面」的措辞：字段集封闭为 `root` / `language` / `depends_on`（软规则章见 desktop-workspace-config）；写面 `create` 的上限 5 与门槛 7 仍是源码常量单点，`config.json` / config schema 中无承载键，前置八 / 九道校验语义零改动 |
| `crates/core/workflow/src/write/create.rs`（签名随动） | Function | `create` 的项目入参改收 `&[BootstrapProject]`（构造面见 desktop-change-worktree「确定性依赖 bootstrap」）；名称 / goal / 冲突 / git / branch / 目录 / 两道上限的校验时序与拒绝面零变化 |

### 模块增量：create 双列建档与前置第十道（worktree-subdir-exec-root）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Function / API / CLI / Component） |
|------|------|------|
| `crates/core/workflow/src/write/create.rs`（`create`） | 建域组合 | 前置校验新增第十道 `vcs.tracked_at_head(main_root, rel)`（`rel = ""` 零 spawn）；建档 `ChangeStateRecord` 同时携 `worktree`（host）与 `exec_root`；`resolve(&exec_root)` 建目录树 + `explore.md`；后置 `exec_root.is_dir()` 断言；`bootstrap(&exec_root, projects, …)` |
| `crates/core/workflow/src/write/create.rs`（`CreateOutcome`） | 出线 DTO | 增 `pub exec_root: Option<String>`（serde camelCase → `execRoot`）；`worktree: String` 语义钉为 host |
| `crates/core/workflow/src/write/promote.rs` | promote 透传 | `promote_explore` → `create` 同参数（执行根由 create 承担；源 explore 读取仍锚主仓 workspace root）；`PromoteOutcome` 增 `warnings`（create 警告原样透传） |
| `src/commands/changes/mod.rs`（`create_change` / `create_change_with`） | 命令面 | 薄包装零新增参数；`CreateOutcome` 原样透传（新增字段随 specta 出线） |
| `packages/desktop/src/views/changes/components/change-create-dialog.tsx` | 成功面 | 落位行 + 条件执行根行（`execRoot = null` 零占位） |
| `crates/core/workflow/src/write/create_test.rs` | 测试 | 前置第十道六形态、双列建档、后置补偿、子目录建域四件套（见 desktop-change-worktree 与提案 AC-2 / AC-3） |
