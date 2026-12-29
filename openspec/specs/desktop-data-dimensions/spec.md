# desktop-data-dimensions Specification

## Purpose

约束 Desktop 后端持久化数据的维度划分与落盘方式：user / workspace 两维度显式化（db 文件归属、模型归属声明、文件布局携带维度语义），workspace 维度数据落盘于全局数据目录下按 workspace 分立的独立 db 文件（确定性寻址、remove 保留文件、零迁移冷启动）。

## Requirements

### Requirement: 数据两维度模型

Desktop 后端持久化数据 SHALL 划分为两个维度，且所有落盘设计（db 文件归属、模型归属声明、文件布局）MUST 显式携带维度语义，MUST NOT 隐式混用：

- **user 维度**：跨 workspace 的 app 状态，生命周期跟随用户，落盘于全局数据目录的全局库（native_db 单库，仅注册 user 维度模型）。代表：workspace 注册表（已落地，模型 `WorkspaceRecord`）；agent 管理配置（已落地，模型 `AgentProviderRecord` / `AgentInstanceRecord`，desktop-agent-management——全局 provider / agent **定义**，不关联 workspace；默认 agent **选择**已改归 workspace 维度，见下行）；通知收件箱（已落地，模型 `NotificationRecord`，desktop-notification-hub——跨工作区单一收件箱，切换工作区不丢未读，记录自带 `root` 归属字符串）；未来租户：设置、窗口状态。
- **workspace 维度**：单 workspace 域内数据（活动历史、绑定元数据、未来的派生缓存与索引等），生命周期跟随 workspace，落盘于全局数据目录 `workspaces/` 子树下按 workspace 分立的独立 db 文件（见「workspace 维度落盘于全局目录 per-workspace db」）。代表：agent 运行历史（已落地，模型 `AgentRunRecord` / `AgentEventRecord`——每条 run 的 cwd 恒为当前 workspace root，运行事件转录随所属 workspace 归档治理）；explore 清单（已落地，模型 `ExploreRecord`——记录自带 root 归属）；change 流程状态（已裁定 2026-10-06，模型 `ChangeRecord` / `PhaseRecord` / `ChecklistItemRecord` / `StepRecord`，见「change 流程状态归 workspace 维度」，落所属 workspace 库）；**workspace 默认 agent 选择**（已落地，模型 `WorkspaceDefaultAgentRecord`——每个工作区独立一个默认 agent id 引用，全局 agent 定义仍为 user 维度）；未来租户：change 缓存、change 索引、关系图谱。

维度语义的载体 SHALL 为 db 文件归属（全局库 vs per-workspace 库）与模型注册分组（两组 `Models` 与库一一对应，见 desktop-workspace-store「全局库与 workspace 库双库布局」）；redb 手写表的 `user_` 前缀表命名随引擎升级（native-db-store-upgrade）退役的留痕不变。新增任何持久化数据 SHALL 在设计时声明所属维度，MUST NOT 混入非本维度库。

#### Scenario: 维度语义显式

- **WHEN** 审查全局库与 workspace 库的模型注册清单与任何新增持久化数据的设计文档
- **THEN** 全局库内全部模型可归入 user 维度，各 workspace 库内全部模型可归入 workspace 维度；新增数据的设计显式声明 user 或 workspace 维度，不存在维度混用的落盘

#### Scenario: agent 运行历史归 workspace 维度

- **WHEN** 审查 `AgentRunRecord` / `AgentEventRecord` / `ExploreRecord` 三模型的落盘位置
- **THEN** 位于所属 workspace 的独立 db 文件（全局目录 `workspaces/` 子树），未落全局库、未落 workspace repo

#### Scenario: change 流程状态归 workspace 维度

- **WHEN** 审查 `ChangeRecord` / `PhaseRecord` / `ChecklistItemRecord` / `StepRecord` 四模型的落盘位置
- **THEN** 位于所属 workspace 的独立 db 文件，与该 change 名下会话转录同库（槽位 join 同库收敛），未落全局库、未落 workspace repo

#### Scenario: agent 定义归 user 维度、默认选择归 workspace 维度

- **WHEN** 审查 `AgentProviderRecord` / `AgentInstanceRecord` 定义模型与 `WorkspaceDefaultAgentRecord` 选择模型的落盘位置与消费方
- **THEN** 定义两模型位于全局库（不关联 workspace，任一壳态可用），未落任何 workspace 库与 workspace repo；默认选择模型位于所属 workspace 库、每个工作区恰一行，引用全局 agent 的稳定 id（定义记录本体不随 workspace 迁移）

#### Scenario: 通知收件箱归 user 维度

- **WHEN** 审查 `NotificationRecord` 的落盘位置与消费方
- **THEN** 位于全局库（跨 workspace 单一收件箱：切换当前根不丢未读、别的工作区的事件同样可见），未落任何 workspace 库与 workspace repo；工作区归属由记录自带 `root` 字符串承载，MUST NOT 依赖跨库 join

#### Scenario: workspace 注册表不因维度模型受影响

- **WHEN** 任一 workspace 维度数据写入、清理或其 db 文件损坏
- **THEN** user 维度的 workspace 注册表仍在全局库原位完好，MUST NOT 被迁移或混入 workspace 维度存储

#### Scenario: 表名前缀退役可考

- **WHEN** 审查现役库文件
- **THEN** 无 `user_*` redb 表残留，维度语义由 db 文件归属与模型注册分组承载且本 requirement 留有适配留痕

### Requirement: change 流程状态归 workspace 维度

change 流程状态（`ChangeRecord` 建档与 active_phase / `PhaseRecord` 相位评估历史 / `ChecklistItemRecord` 评估 checklist / `StepRecord` 步骤审计——原「workflow 过程数据」裁定的 run / phase 记录租户）SHALL 归 **workspace 维度**（2026-10-06 拍板，取代原 user 维度裁定）：落所属 workspace 的独立 db 文件，MUST NOT 落 workspace repo（db 在 app-data，git 零触点），MUST NOT 落全局库。裁定理由：PhaseRecord 会话槽位与该 change 名下 executor / evaluator / decision 会话（`SessionRecord`，workspace 库）构成 join 一等查询，级联与归属治理要求同库收敛（store 惯例禁跨库引用）；「记录在 db、产物在磁盘」与 ExploreRecord 先例同构。原 user 维度裁定的其余对象（phase 背后的完整 agent 执行明细与事件流）本就落 workspace 库（`SessionRecord` 系转录单表），原裁定在其首个写入方到场时整体反转、无存量数据受影响。磁盘 change 目录只承载 markdown 产物；`workflow.json` 退出 desktop 载体面（双向墙，见 desktop-change-state-store）。

#### Scenario: 状态维度声明

- **WHEN** 审查 change 状态四模型的设计与落盘
- **THEN** 模型声明 workspace 维度、落所属 workspace 库，未落 workspace repo 或全局库

#### Scenario: 槽位 join 同库收敛

- **WHEN** 由某 PhaseRecord 的会话槽位 id 反查其 executor / evaluator / decision 会话及转录
- **THEN** join 在同一 workspace 库实例内完成（无跨库引用），详情抽屉逆查为库内一等查询

#### Scenario: 数据不进 repo

- **WHEN** 审查 change 状态四模型的落盘位置
- **THEN** workspace repo（含 `.openspec/` 树与 `openspec/changes/`）内无任何 change 状态 db 落盘数据，磁盘 change 目录只有 markdown 产物

### Requirement: workspace 维度落盘于全局目录 per-workspace db

workspace 维度数据 SHALL 落盘于**数据根下按 workspace 分立的 db 文件**（`<数据根>/workspaces/` 子树，每 workspace 恰一个独立 db 文件；数据根为 prod 构建的 `<home>/.dev-team` 或 dev 构建的 `<home>/.dev-team/dev`，判别与解析见 desktop-build-modes「数据根三分优先级与路径校验」），MUST NOT 落 workspace repo（数据不进 repo，gitignore 分型与克隆可重建两笔约束随之消灭），MUST NOT 落全局库与 workspace 维度库混居。文件路径 SHALL 由 canonical root 经单点纯函数确定性派生（同根恒同名、异根不同名，见 desktop-workspace-store「workspace 库文件确定性寻址」）；派生收口约束替代原「foundation layout 解析器收口」在本维度的适用（layout 解析器约束 openspec 域目录树，与 db 落位分属两域，互不越界）。`workspaces/` 子树 SHALL 是数据根的唯一子路径成分：本维度 MUST NOT 出现第二处根拼接或模式分支（根由 desktop-app 单点解析后整体注入）。workspace 库文件的生命周期 SHALL 跟随 workspace 注册：`remove_workspace` MUST NOT 删除库文件（重加同 root 历史完整恢复），孤儿文件治理留待二期。存量数据 SHALL 零迁移处置（用户裁定，2026-09-29：无需考虑兼容历史数据），旧单库惰性废弃（见 desktop-workspace-store「全新文件组冷启动与旧库惰性废弃」）；dev / prod 两模式之间的数据亦 MUST NOT 互相迁移或拷贝种子（模式切换后 dev 侧冷启动为空库为既定接受面，见 desktop-build-modes）。

#### Scenario: 数据不进 repo

- **WHEN** 审查任一 workspace 维度模型的落盘位置
- **THEN** 位于数据根 `workspaces/` 子树对应 workspace 的 db 文件，workspace repo（含 `.openspec/` 树）内无任何 db 落盘数据

#### Scenario: 每 workspace 物理隔离

- **WHEN** 应用注册并使用两个 workspace 后审查磁盘
- **THEN** `workspaces/` 子树下存在两个独立 db 文件，各自仅含本 workspace 的记录；任一文件损坏不波及另一 workspace 与全局库

#### Scenario: 移除注册文件保留

- **WHEN** `remove_workspace` 移除某注册项
- **THEN** 对应 workspace db 文件保留原位，重新添加同根目录后历史完整恢复

#### Scenario: 模式间零迁移

- **WHEN** 从 prod 构建切到 dev 构建（或反向），并注册同一 workspace 根
- **THEN** 各自模式下 `workspaces/` 内的库文件独立存在、互不读取；无拷贝种子、无搬移、无模式感知的迁移代码路径

### Requirement: 通知渠道配置归 user 维度

通知渠道配置（`NotificationChannelRecord`——外部 IM 渠道（WPS 协作）的启用开关与接收人，字段面见 desktop-notification-hub「通知渠道配置与命令面」）SHALL 归 **user 维度**：落全局库（与 `WorkspaceRecord` / `AgentProviderRecord` / `AgentInstanceRecord` / `NotificationRecord` 同库），MUST NOT 落任何 workspace 库与 workspace repo。维度语义显式：渠道配置是用户级、跨工作区、不随当前根切换。记录 MUST NOT 携带任何凭证字段——应用凭证为构建期内置常量，不落库（见 desktop-notification-hub「应用凭证构建期内置与机密边界」）。

#### Scenario: 渠道配置归 user 维度

- **WHEN** 审查 `NotificationChannelRecord` 的落盘位置与消费方
- **THEN** 位于全局库（跨 workspace 用户级配置：切换当前根不丢、不随根重写），未落任何 workspace 库与 workspace repo；记录字段无凭证

#### Scenario: workspace 库零渠道配置

- **WHEN** 以 workspace 库 scope 查看模型清单
- **THEN** `NotificationChannelRecord` 不在其中；workspace 维度模型清单零变化

## Module Contract

| 模块/概念 | 维度 | 关键契约 |
|------|------|----------|
| 全局库（全局数据目录，native_db） | user | user 维度落盘载体（单库）；`WorkspaceRecord` / `AgentProviderRecord` / `AgentInstanceRecord`（定义面；v2 无默认标记）；change 流程状态 MUST NOT 落此（原 user 维度裁定 2026-10-06 反转留痕） |
| workspace 库（`workspaces/` 子树，每 root 一文件） | workspace | `AgentRunRecord` / `AgentEventRecord` / `ExploreRecord` / `SessionRecord` + change 状态四模型 + `WorkspaceDefaultAgentRecord`（默认选择）；路径派生单点、确定性、不进 repo；remove 保留文件；零迁移冷启动 |
| `ChangeRecord` 系四模型 | workspace | change 流程状态租户；槽位 join 与级联治理同库收敛；双向墙下 workflow.json 退出载体面 |
| 未来租户归位 | 以维度声明为准 | change 缓存、change 索引、关系图谱等按维度声明落位；跨 workspace 知识网（若出现）须单独声明维度，不默认归入任一维度 |
| workspace 维度落盘面（`crates/infra/store` 的 `workspaces/` 子树寻址） | workspace | 父目录 = 注入的数据根，子树名 `workspaces` 为唯一路径成分；MUST NOT 出现第二处根拼接、MUST NOT 感知构建模式 |
| 数据根来源（desktop 壳 `env` 模块 → `WorkspaceStores::open`） | 注入值（模式派生） | 根的三种取值（`prod` / `dev-default` / `env`）由 desktop-build-modes 单点产出，本维度只消费注入值 |

### 模型增量：通知收件箱的维度归属（backend-notification-hub）

| 模块/概念 | 维度 | 关键契约 |
|---|---|---|
| 全局库（全局数据目录，native_db） | user | 用户维度落盘载体；本变更补 `NotificationRecord`（通知收件箱），与 `WorkspaceRecord` / `AgentProviderRecord` / `AgentInstanceRecord` 同库 |
| `NotificationRecord` | user | 跨工作区通知历史与未读；`root` 字符串承载工作区归属（禁跨库 join）；字段面见 desktop-notification-hub，库归属见 desktop-workspace-store |
| workspace 库（`workspaces/` 子树） | workspace | 零改动：收件箱 MUST NOT 落此维度；跨工作区可见性正是选 user 维度的理由 |

### 模型增量：通知渠道配置归 user 维度（notify-wps-collab）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块（FQN） | 维度 | 关键契约 |
|---|---|---|
| `Backend.Infra.Store` | user | 全局库模型组补 `NotificationChannelRecord`（`native_model` 新 id = 21 / version = 1）；`MODEL_ENTRIES` 登记一行（user 维度）；`///` doc 派生表与字段说明；读写方法（get / upsert）；记录无凭证字段 |
