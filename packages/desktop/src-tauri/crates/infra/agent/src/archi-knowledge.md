# 架构模型须知

## 三资产分工
TOML 答拓扑：谁在谁的里面、谁依赖谁。协议文件（`<入口主干>.i.rs` / `<入口主干>.i.ts`，**手写真相**，唯一凭据）答接触面：跨过这条边时它长什么样；地址由 TOML `api` 三态给出（省略 = 由 `entry` 派生 / `"none"` = 尚未定义 i 文件 / 路径 = 显式协议地址）。md 答理由：以跨 api 视角写业务功能与注意事项，不按接口叙事。过度设计 = 回答自己不该回答的那个。文档是产品面（架构页渲染给用户读）。

## 协议写法（语言原生，手写、签名只写一次）
- **Rust**：`trait Ops { … }` 是 op 的唯一声明面（非 `pub`；头部加 `#[allow(dead_code, async_fn_in_trait)]`）；签名写一次——方法默认体里转发 `super::` 同名实现（单行，参数/返回不符由编译器报）；async 直接写 `async fn`；`pub struct` / `enum` / `type` 是 type；`pub use …::X;` 是 reexport。公共面判据：`trait Ops` 的方法 = op、`pub struct` / `enum` / `type` = type、非 `pub` = 内部。
- **TS**：`export declare function` / `export declare const` 是 op、`export declare class` 是 class、`export interface` / `export type` 是 type；**反向只认 `export declare`**，有体实现不进协议；async 写 `Promise<T>`。
- **见证**：Rust 写空 `impl Ops for ()`（即 `impl Ops for () {}`，仅作 S2 标记；签名在 trait 默认体里）；TS 写 `<名> satisfies typeof apiGen.<名>;`。
- **踩坑 T1–T9**：T1 `typeof import()` 被禁（须命名空间类型导入）· T2 见证不用 const 绑定形式（未用告警）· T3 见证用 `satisfies` 表达式语句 · T4 `declare async` 非法（写 `Promise<T>`）· T5 协议 class 成员显式 `public`、constructor 不写 `public` · T6 未用的类型导入另计告警 · T7 类型循环合法 · T8 `declare` 写在 `.ts` 合法、含 `export` 即模块 · T9 `satisfies` 对 class 验构造 + 静态侧。
- **实现侧须知**：Rust 走 `#[path] mod api_gen`、TS 走命名空间类型导入；接线 / 见证 / 跨元素纪律见协议文件头注释，`archi_contract(action = "format")` 刷。
- **命名**：协议里的名字就是源码标识符，逐字相等，不做大小写折叠或驼峰归一；Rust 类型 `PascalCase`、方法 `snake_case`、trait 名恒 `Ops`；文件内不得重名。
- **格式**：头注释块由 `archi_contract(action = "format")` 幂等刷，块内文本 MUST NOT 手改；缺盘不造、孤儿不动。

## 模块文档要点
五类要点（段名与段数自定；有则写、无则省，不为凑类造内容）：
- 定位与功能：模块是什么、为什么存在、对外承担什么；
- 环境背景：`apis` / `types` 依赖之外的边界——运行环境、外部系统、调用方约定、不归它管的事项；
- 模块内共识：不写在协议上、但改代码前必须知道的约定（错误处理、并发、生命周期、命名）；
- 关键状态 / 枚举 / 配置：取值全集与含义、默认值、状态迁移；
- 特殊场景：按 Q&A 记「条件 → 反应」（什么条件下出现、应作何反应）。
单个 api 的调用语义 / 边界 / 失败条件写进协议该声明的 doc 注释。文档写业务功能与注意事项、语义 / 默认值 / 迁移条件，不写协议语法（`trait Ops` / `export declare` / `#[path]`）；类型与签名归协议。

## 拓扑与登记两层
拓扑（人的决策）：元素 / `kind` / 层级 / 关系方向与 `desc` / `summary` / `metadata`；登记簿（代码与磁盘事实）：`path` / `entry` / `api` / 关系上选用的名字。判据：该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记，不能 ⇒ 拓扑。
关系方向 = `from` 依赖 `to`；`apis` = 值依赖（TS 无 `type` 标记的具名 import/export；Rust 值引用），`types` = 类型依赖（TS `import type` / `export type`；Rust 无值引用）——用法与清单不符时改代码，glob / namespace / `export *` 名字不可枚举 ⇒ `globImport` 提示并改具名 import。
元素身份是 FQN，目录只是布局；资产路径经 `archi_detail` 或派生路径段取，MUST NOT 手拼目录。
`summary` 写一句话定位；`desc` 写关系原因；展开的理由与场景归模块文档，互相不复述。
`path` 是元素的**覆盖范围**（多值，目录或文件）：它回答「这个元素持有哪些代码」，MUST NOT 被当作入口。
`entry` 是元素的**唯一出入口**（三态）：省略 = 未声明（设计阶段，`apiEntryMissing` 一条提示）/ `"none"` = 明说无入口 / 单值 repo 相对路径 = 有入口（形态非法或不在盘即不可用）——可用入口 MUST 落在 `path` 覆盖范围内。
`api` 是**协议地址指针**（三态）：省略 = 由 `entry` 派生（`<入口目录>/<入口主干>.i.<ext>`）/ `"none"` = 尚未定义 i 文件 / 路径 = 显式协议地址（同样 MUST 落在 `path` 内）。

## 设计顺序
跨相位：先拓扑 → 再接触面 → 最后理由（模块文档）。

## 三条不可越界
- 文档不列接口、不写协议语法：导出名 / 签名 / 类型形状归协议文件；历史 fence 读面不读、MUST NOT 新增。
- 协议不写理由：单个 api 的 doc 注释写调用语义、边界与失败条件，MUST NOT 写实现细节、MUST NOT 复述整段理由（理由归模块文档）。
- TOML 不造空元素：每个元素至少一条接触面（`path` / 边 / 导出）。

## 工具面
全相位读四件：`archi_search` 发现 / `archi_detail` 定位与三资产 / `archi_resolve` 坐标（文件 / 目录 / 集合 → 元素、资产在盘、缺口、一跳）/ `archi_check` 判定（问题 + 位置 + 原因）；写两件：`archi_element` / `archi_relation`——参数面即字段清单，坏文本零落盘；MUST NOT 手拼 TOML。
**冷启动**：无模型（模型声明目录为空）→ `archi_element(upsert, 单段 FQN, kind, file, create=true)` 声明第一个元素（首元素只能单段 FQN + 显式 `file`）。
**探索顺序**：文件 / 目录 / 一把锚点 → `archi_resolve`；已知模块 → `archi_detail`；追依赖 / 影响面 → `archi_trace`；哪里违反判据 → `archi_check`；协议格式化 → `archi_contract(action = "format")`。
**读法**：协议看声明名即定义，不必整读；文档正文必须整读，MUST NOT 用 grep / offset 拼凑。

两格例外：`archi_trace`（多跳 / 子树聚合）与 `archi_contract`（协议格式化）只在登记与接触面的写权会话与 change 通用会话下发；本会话未下发者即不属本相位，MUST NOT 调用。
**可用性**：工具面以本会话实际下发为准——未下发的工具不属本会话。

**协议文件**：手写真相，落实现入口同级；写闸只吃本文件（语法 + 命名），跨文件纪律归轮末 `archi_check`。

工具表达不了的才手改，改完 `archi_detail` 自查（结构诊断带 `file:line`）；`archi_check` 非空即逐条修（`passed = false` 的条目先修，其余也应逐条处理）；`config.json` 管 `ignore` / `exclude`——`ignore` 条目必填 `checks`（要免的检查项，多选；缺 `checks` 即非法）：元素级检查写 `element`，成对检查写 `from` + `to`，`reason` 必填。

## 留给判断
`kind` / `path` / `api` / 依赖的选择是判断，没有唯一答案。三值的语义各有边界：
- `package`：一个包（最小编译单元 / 独立依赖），`path` 至多一条包根，纯容器可留空；
- `module`：模块（crate / 目录型模块 / 视图 / 单文件组件），`path` 必填、可多条；
- `composite`：纯分层容器（不承载实现，可嵌套在任意类型之上）。
接口面留白写空协议（`trait Ops {}` + 无类型 / `export {}`），不要编造导出。`api` 三态：省略 = 承诺协议（由 `entry` 派生地址，文件不在盘即 `apiMissing`）；`"none"` 显式无协议面（不写 i 文件）；显式路径 = 协议在别处。**i 文件在盘但空声明 = 留白；i 文件不在盘 = 缺失**，两者不同。
