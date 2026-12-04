# Backend.Core.Workflow

## 职能

change 流程状态在 Rust 侧的单一权威，五块东西同住一个 crate：**相位表**（计划图的静态声明——
每个相位的步序列、产物清单、前置依赖、回溯资格，以及 14 份角色提示词的编译期装配）、**写面**
（相位机各操作：相位推进 / 开相 / 落账 / 回跳 / 归档 / 建删改与 run 收口）、**读面**（change
列表 / 详情聚合 / explore 扫描，纯读）、**状态缝**（`ChangeStateStore` port + 中性状态类型与
线词表）、**产物信封与插件注册表**（`ArtifactEnvelope` + 静态 `PLUGINS` + 两个自包含插件）。

**边界**：零 Tauri 指令、零子进程、零 tokio / async runtime。落库经 port 缝由壳层装配
`infra/store` 的实现——本 crate 的**普通**依赖里没有 `store`（测试半边用 `dev-dependencies`
成环，cargo 允许这条环，先例写在 `Cargo.toml` 的注释里）。业务依赖只有 `agent`（相位表的模型
档位取会话词表）与 `foundation`（流程产物与变更目录的路径派生），其余是 serde / specta / tera
/ time / uuid 一类线面与渲染工具。

## 承载理由

- **四层消费者共用同一套词表，词表只能待在依赖图的下半截**：编排按相位表推进并读写流程产物，
  `infra/store` 承载 change 域记录的落库类型，`infra/vcs` 持仓库探测与安装运行的类型，壳做
  命令面装配。词表跟着任何一方走，另外三方就要反向依赖那一层；放这里四者都只往下指。同一份
  理由解释了「读面为什么与写面同 crate」：`ChangeSummary` / `ChangeDetail` 与写面共用
  `ChangeStatus` / `StepKind` 与相位表，拆开要么复制类型、要么让读面回指写面。
- **相位表与提示词必须同批进编译期**：14 份 prompt 是 `include_str!` 的显式字面路径装配
  （无 `<role>` 间接读取），`PhaseAgentSpec.prompt` 因此恒为 `&'static str`——改文本即改内嵌
  字节，断言与正文的对拍在同一次编译里成立。提示词若走运行期读盘，「这个相位该带哪份角色
  知识」就退化成一个只能在部署现场才发现的问题。
- **状态缝朝下开、实现朝上装**：core 零 infra 依赖是层级纪律，写面又是 sync（store 是同步
  操作面）。两条约束合起来只留下一种形态——`ChangeStateStore` 桩在 core，实现在 `infra/store`，
  由壳层注入；写面自身不持有句柄、不开连接、不认路径。
- **产物识别做成静态注册表而不是分支**：新增一类产物 = 新增一个插件模块 + 在 `PLUGINS` 追加
  一行，扫描循环 / DTO / 前端路由零硬编码分支；候选来源是相位表声明的 `artifact_manifest`
  （白名单驱动，全树扫描已整体退役），所以「哪个文件算什么产物」只有一个事实源。
- **提示词是编译期文本而非配置**：它随产品发布走，不走工作区配置、不进数据库、不改一行就能
  换——「角色知识怎么改」因此是一个代码变更，而不是一个现场开关。

## 不变量

- **双向墙**：desktop 全链 MUST NOT 读或写 `workflow.json`；状态只从 workspace 库来，落库只
  经 `ChangeStateStore`。文件形态的保形逻辑随载体退役，字段演进走 native_model 版本机制
  （实现在 `infra/store`，本 crate 只持中性类型）。
- **写面保持 sync**：相位机操作 MUST NOT 引入 tokio / async runtime。这不是风格偏好——读路径
  的消费方不该因为写面引入运行时而重编译。
- **相位表单源**：`steps` / `artifact_manifest` / `prerequisites` / `backtrackable` 都是表内
  自描述；stale 传播、回溯白名单与产物清单 MUST NOT 另立独立 `match`。表结构变化即漂移，
  这条约束靠「唯一事实源」成立，不靠人工对表。
- **提示词的唯一运行期槽位是 `{{change}}`**（由 `phase_next` 以记录 name 经 tera 渲染）；其余
  文本逐字静态。
- **出口面按子模块分组，crate 根不另做扁平再导出**：`lib.rs` 只有五个 `pub mod`（`model` /
  `state` / `queries` / `artifacts` / `write`），各自在自己的 `mod.rs` 收口再导出；调用方按
  语义取道（`write::phase_next`），不在根上开第二个同名出口。

## 契约面

**本模块的接口定义留白**（`$defs {}` + `properties {}`）。成因是两条硬事实，不是「还没写」：

- **契约词汇表达不了本 crate 的主要出口**。写面每个操作的落库半边都带 `store: &dyn
  ChangeStateStore` 这种接收器形态的依赖，错误面是 `Result<_, StoreFault>` 或 `Result<_,
  String>`，而契约的操作签名里没有「trait 对象」这一位；`StepKind::as_str` / `StepNode::group`
  一类 trait 方法连接收器位都没有——硬写只会得到一条类型对不上的见证行（`apiSignatureMismatch`
  恒红）。`run_start` / `run_finish` 的成功值又是 `()`，契约词汇里只能落成占位。
- **形状声明错了比留白更坏**。`ChangeStateStore` 是 trait，`ChangeStatus` / `StepKind` /
  `StepGroup` 一族是封闭词表（变体序与 serde 线格式即契约），把它们压成 `type: object` 的空壳
  会连自动构造器一起产出——生成物就成了一条看似成功、实则与代码对不上的承诺。

代价如实记账：本模块当前恰好一条 `apiUndeclared`——导出面在代码里（`write/mod.rs` 的 `pub use`
清单 + 各子模块 `mod.rs`），契约里没有。补它得先把契约词汇扩到能表达接收器位与 trait 方法，
属独立裁决，MUST NOT 靠放松判据。留白期间形状与线面稳定性由代码与绑定生成守：`crate::state`
是线词表的单点，`write/mod.rs` 是写面出口的单点。

## 不归它管

表结构、事务、迁移与落库实现归 `infra/store`；进程推进循环、worker 调度、门禁反馈边与运行史
编排归 `core/orchestration`；命令面、事件广播与 store 装配归壳；仓库探测与 worktree 的**实现**
归 `infra/vcs`（本 crate 只持 port 与数据类型）；前端呈现、产物渲染与四档呈现的映射归 Desktop
侧；提示词里描述的工具语义归各工具的持有者（`core/archi` 与 `infra` 侧），本 crate 只装配文本。
