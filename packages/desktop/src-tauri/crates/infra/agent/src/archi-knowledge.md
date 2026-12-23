# 架构模型须知

## 三资产分工
TOML 答拓扑：谁在谁的里面、谁依赖谁。schema（唯一凭据）答接触面：跨过这条边时它长什么样。md 答理由：以跨 api 视角写业务功能与注意事项，不按接口叙事。过度设计 = 回答自己不该回答的那个。文档是产品面（架构页渲染给用户读）。

## 接口导出面：class / function / pure type
`properties` 的键就是模块的唯一导出面，每键三选一：
- **class**：顶层内联 `x-class`，或 `$defs.<名>` 定义 x-class 并在 `properties.<名>` 用 `$ref` 导出。状态写进类条目的 `properties`（非 `x-function` 成员 + `required`）；行为写 `x-constructor`（构造，名字固定 `new`）、`x-static`（静态方法）与 `properties` 里的 `x-function`（实例方法）；实例方法要改状态时写 `mutates: true`（生成 `&mut self`，缺省 / false 是 `&self`）。
- **function**：`properties` 里带 `x-function` 的键。
- **pure type**：`$defs` 持数据形状，`properties.<名>` 用 `$ref` 导出。

公共面只看 `properties`：`$defs` 只放形状，导出的 class / 类型必须在 `properties` 有同名条目；未导出的 `$defs` 是内部定义（不可作关系名，元素内代码仍公开）。`.i.rs` / `.i.ts` 只含声明（struct / `<C>Protocol` / 类型形状），实现写在手写文件里——class 写 `impl <C>Protocol for <C>`，函数写函数体；入口文件用 `#[path = "<入口主干>.i.rs"] mod api_gen;` + `pub use api_gen::*;` 引入生成物，手写实现与 `mod api_gen` 同模块。

跨元素复用类型写 `$ref`：同一 crate 内、非引用方祖先的元素都可引用（兄弟 / 更深 / 同 crate 旁支）；跨 crate 或指向祖先行不通。目标必须在目标 `properties` 导出。引用串用 `link` 算（MUST NOT 手拼 `../` 层数）；父元素对子元素的透传仍逐项显式声明，MUST NOT 自动推导。op reexport 形态：`properties.<别名>` 用 `$ref` 指向同 crate 子元素 schema 的 op（`<相对前缀><叶段>.schema.json#/properties/<op>`；子留 `validate`、父出 `ask_validate`）；`.i.rs` 出 `pub type AskValidate = crate::ask::Validate;`（手写父 `pub use ask::validate as ask_validate;`）。跨元素复用类型的生成形态：`.i.rs` 出 `pub use <模块路径>::<名>;`（父 `pub`、目标 `module` 为 `pub(crate) use`），`.i.ts` 出 `export type { Validate as AskValidate } from '<specifier>';`；查表缺席只出 `// 透传自` 注释。

**命名**：schema 的符号键（导出名 / `$defs` 键 / 方法 / `x-static` / 参数）就是目标语言源码里的标识符——按元素实现语言的习惯写（Rust 用 snake_case、TS 用 camelCase），生成器原样出线、不做跨语言大小写转换，关系图上的名字与代码一致；Rust 关键字位由生成器加 `r#`。唯一的派生名是 `.i.ts` 的函数类型别名 `<F>`（函数键的 PascalCase，如 `elementToString` → `ElementToString`；伴生名，不进模型，导出值名仍是 schema 键）。数据字段键是 wire 名（Rust 本地名由生成器机械派生、TS 原样）。同一概念既要 class 又要数据时：形状相同直接复用 class（生成 struct 的字段就是线面）；形状不同才另立数据形状——class 保留概念名、数据用角色后缀（语义后缀优先，如 `Summary` / `Data`；MUST NOT 用 `Protocol` / `Constructor`）；class 只是内部实现、数据才是对外契约时反过来。两份产物 MUST 用不同名字（同名即 `E0428`）。

## 模块文档要点
五类要点（段名与段数自定；有则写、无则省，不为凑类造内容）：
- 定位与功能：模块是什么、为什么存在、对外承担什么；
- 环境背景：`apis` / `types` 依赖之外的边界——运行环境、外部系统、调用方约定、不归它管的事项；
- 模块内共识：不写在接口上、但改代码前必须知道的约定（错误处理、并发、生命周期、命名）；
- 关键状态 / 枚举 / 配置：取值全集与含义、默认值、状态迁移；
- 特殊场景：按 Q&A 记「条件 → 反应」（什么条件下出现、应作何反应）。
单个 api 语义 / 约束写进 schema 描述位（如 `x-function.description`）。文档写业务功能与注意事项、语义 / 默认值 / 迁移条件，不写契约语法（`x-class` / `$ref`）；类型与签名归 schema。

## 拓扑与登记两层
拓扑（人的决策）：元素 / `kind` / 层级 / 关系方向与 `desc` / `summary` / `metadata`；登记簿（代码与磁盘事实）：`path` / `entry` / 关系上选用的名字。判据：该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记，不能 ⇒ 拓扑。
关系方向 = `from` 依赖 `to`；`apis` = 值依赖（TS 无 `type` 标记的具名 import/export；Rust 值引用），`types` = 类型依赖（TS `import type` / `export type`；Rust 无值引用）——用法与清单不符时改代码，glob / namespace / `export *` 名字不可枚举 ⇒ `globImport` 提示并改具名 import。
元素身份是 FQN，目录只是布局；资产路径经 `archi_detail` 或派生路径段取，MUST NOT 手拼目录。
`summary` 写一句话定位；`desc` 写关系原因；展开的理由与场景归模块文档，互相不复述。
`path` 是元素的**覆盖范围**（多值，目录或文件）：它回答「这个元素持有哪些代码」，MUST NOT 被当作入口。
`entry` 是元素的**唯一出入口**（三态）：省略 = 未声明（设计阶段，`apiEntryMissing` 一条提示）/ `"none"` = 明说无入口 / 单值 repo 相对路径 = 有入口（形态非法或不在盘即不可用）——可用入口 MUST 落在 `path` 覆盖范围内。

## 设计顺序
跨相位：先拓扑 → 再接触面 → 最后理由（模块文档）。

## 三条不可越界
- 文档不列接口、不写契约语法：导出名 / 签名 / 类型形状 / schema 写法归 schema；历史 fence 读面不读、MUST NOT 新增。
- schema 不写理由（模块级）：`x-function.description` 写单个 api 的调用语义、边界与失败条件，MUST NOT 写实现细节、MUST NOT 复述签名；`x-` 面封闭为 `x-function` / `x-class` / `x-common` / `x-constructor` / `x-static`。
- TOML 不造空元素：每个元素至少一条接触面（`path` / 边 / 导出）。

## 工具面
全相位读四件：`archi_search` 发现 / `archi_detail` 定位与三资产 / `archi_resolve` 坐标（文件 / 目录 / 集合 → 元素、资产在盘、缺口、一跳）/ `archi_check` 判定（问题 + 位置 + 原因）；写两件：`archi_element` / `archi_relation`——参数面即字段清单，坏文本零落盘；MUST NOT 手拼 TOML。
**冷启动**：无模型（模型声明目录为空）→ `archi_element(upsert, 单段 FQN, kind, file, create=true)` 声明第一个元素（首元素只能单段 FQN + 显式 `file`）。
**探索顺序**：文件 / 目录 / 一把锚点 → `archi_resolve`；已知模块 → `archi_detail`；追依赖 / 影响面 → `archi_trace`；哪里违反判据 → `archi_check`；契约产物（起草 / 重生成）→ `archi_contract`。
**读法**：接口看键名即定义，不必整读；文档正文必须整读，MUST NOT 用 grep / offset 拼凑。

两格例外：`archi_trace`（多跳 / 子树聚合）与 `archi_contract`（`bootstrap` 双草稿 / `generate` 生成物重生成）只在登记与接触面的写权会话与 change 通用会话下发；本会话未下发者即不属本相位，MUST NOT 调用。
**可用性**：工具面以本会话实际下发为准——未下发的工具不属本会话。

**生成物**：`.i.rs` / `.i.ts` 由接口定义渲染、落在入口同级，`archi_contract(action = "generate")` 统一写，MUST NOT 手改生成物。

工具表达不了的才手改，改完 `archi_detail` 自查（结构诊断带 `file:line`）；`archi_check` 非空即逐条修（`passed = false` 的条目先修，其余也应逐条处理）；`config.json` 管 `ignore` / `exclude`——`ignore` 条目必填 `checks`（要免的检查项，多选；缺 `checks` 即非法）：元素级检查写 `element`，成对检查写 `from` + `to`，`reason` 必填。

## 留给判断
`kind` / `path` / `api` / 依赖的选择是判断，没有唯一答案。三值的语义各有边界：
- `package`：一个包（最小编译单元 / 独立依赖），`path` 至多一条包根，纯容器可留空；
- `module`：模块（crate / 目录型模块 / 视图 / 单文件组件），`path` 必填、可多条；
- `composite`：纯分层容器（不承载实现，可嵌套在任意类型之上）。
接口面留白写空 schema（`$defs {}` + `properties {}`），不要编造导出。`api` 两态：`declared` 承诺接口面（留白写空 schema 在盘）；`none` 显式无接口面（不写 schema）。空 schema 在盘 = 留白；schema 文件不在盘 = 缺失，两者不同。
