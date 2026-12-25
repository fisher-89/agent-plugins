# desktop-archi-agent（delta）

## MODIFIED Requirements

### Requirement: 模型 = 源码（两条写入口与写纪律）

架构模型文件 SHALL 与源码同权：agent SHALL 直改 `<archi_dir>/models/**/*.toml`（每元素一份、与 `<叶段>.md` 同目录伴生）。**写模型有两个入口，MUST NOT 存在第三个**：

| 入口 | 形态 | 失败语义 | 定位 |
|---|---|---|---|
| 专用写工具 `archi_element` / `archi_relation` | 结构化参数面（`desktop-archi-agent`「archi 写工具面」） | **坏文本不可产出**：渲染 → 重解析自证 → 回读一致，任一失败即 `Err` 且零落盘 | **canonical**：键形 / 值域 / 祖先 / 落点 / 契约告警全在工具里 |
| `write` / `edit` 手改 | 自由文本 | **写坏模型仍是合法状态**：由读取面报错（结构诊断 `file:line`、画布停摆、`archi_preclose` 兜底） | **second path**：工具表达不了的（批量整理 / 手动归位）才用，改完必须自查 |

两条与文件序相关的边界 SHALL 与本表同批成立：

- **section 序由写面维持**：专用写工具的产出恒满足「元素区在关系区之前」（见 `desktop-archi-model`「写入序不变量」）；手改把 `[[relation]]` 写到元素表之前的文件，下一次工具写会归位（规范化承担，无搬迁报告字段）。
- **手改的正当余量 = 批量整理与手动归位**：MUST NOT 把手改的适用边界再表述为「重排文件」——整份文件的 section 序归位已由每次工具写承担。

写权（谁能写）与写入口（怎么写）是两件事，MUST NOT 混说：

- **写权 SHALL 有且只有两条通路**，且**通路 A 按相位收窄**：

| 通路 | 触发面 | 执行根 | 确认时机 | 归属能力 |
|---|---|---|---|---|
| A（既有，按相位收窄） | change 流程相位会话——**仅 `phase ∈ {proposal, dev-design, code-analyze}` ∧ `role = executor`** | `detail.worktree` | 回合末归档确认面（模型区块 + 冲突分流） | `desktop-change-archive` |
| B（既有） | 架构页通用会话（`source = "archi"`），不限相位 | workspace root（主仓，`cwd = null` 回落） | 事后 `git diff` 评审 + 用户手动刷新校验 | `desktop-archi-chat` |
| C（既有） | change 详情通用会话（`source = "change"` ∧ 单段 `source_ref` = change id） | `detail.execRoot ?? detail.worktree`（worktree 执行根；**不触主仓基线**） | 与 change 其他改动同样随 worktree 归档评审 | `desktop-change-chat` |

- **写权是强制面问题，不是工具面问题**：`archi` crate 全程只读盘（模型唯一落盘点是 `write_atomic` 与 `fs::remove_file` 两形态），故「写入口」才分工具 / 手改两种；写权政策实做是**掐掉其余相位对 `models/**` 的射程**——由会话级写入禁区（第三规则来源）承载，见 `desktop-write-protection`「会话级写入禁区（相位锁）」。两写工具只在写权放开的相位下发（矩阵与写权锁同集，见「archi 工具面注入与 (phase, role) 矩阵」）；MUST NOT 出现「有工具但无写权」或「有写权但无工具」的错配。
- **契约资产（`models/**`）同属写权面**：模块文档（`.md`）与模型 toml 同目录同相位开放——可写 ⟺ 架构页会话 ∨（`proposal` / `dev-design` / `code-analyze` 的 `executor`）；实现相位对该目录的手改由**会话级相位锁**拒绝（锁面表与拒串归 `desktop-write-protection`）。理由：`apiMissing` / `apiRelationMismatch` 是 `error` 档判据，「改契约迎合代码」必须从结构上不可达，否则 `error` 档名不副实。**相位锁不是写前校验**：它按相位掐通路、不判文本自洽——写权相位内用 `write` 写坏一份 `.md` 不归写闸管，写坏模型仍由读取面报错。
- **两条失败语义 MUST NOT 混为一句**：写工具面 MUST NOT 产出坏文本（自证链使它结构上不可达）；手改面 MUST NOT 因加工具而收紧——**写坏模型仍由读取面报错**（`archi_detail` 的结构诊断带 `file:line`、画布停摆态、`archi_preclose` 读数）。MUST NOT 把「写盘前校验」当写权护栏（`write` / `edit` 对**接口定义文件之外**的一切路径零预校验是既有承诺）。
- **两条推论（政策是绝对命题，不是步骤枚举）**：
  - **`dev-design/evaluator` 被锁**：白名单按 `(phase, role)` 而非 phase——评审批次不写模型、不写契约。
  - **`explore` / `debug` 也被锁**：两者不是「步骤」，但政策覆盖一切来源；explore 的 `edit` 只服务笔记，锁模型零损失。
- **不依赖运行时审批**：写盘那一刻 MUST NOT 要求用户确认（工具分派链只有 `deny`，无挂起等确认能力）。通路 A 的设计权由「回合必须人工确认」承载；通路 B 的设计权由事后 diff 评审 + 手动刷新可见性承载（MUST NOT 承诺写盘前拦截）。
- **内置锁面仍不纳入**：`<archi_dir>/models/**`（模型 toml 与契约资产同目录）与架构域配置 MUST NOT 进入 `write_protection` 的**内置**锁面（内置规则是相位无关的绝对路径 glob，纳入即等于两条通路都改不了）；相位条件的锁 SHALL 走**会话级**规则面（见 `desktop-write-protection`「会话级写入禁区（相位锁）」）。
- **两通路并存，互不替代**：MUST NOT 因通路 B 存在而移除通路 A（change 侧 worktree 隔离 + 归档确认仍是「改动随 change 一起评审」的唯一形态）；亦 MUST NOT 因通路 A 收窄而收紧通路 B（架构页会话的用途恰是「不进 change 也能维护模型与契约」）。
- **场景归属**：冷启动生成骨架 / 增量维护（新增或重构模块）/ 按现状补声明 / 直接修复图或文档错误，四类场景 SHALL 可走任一条通路（走 change 时落写权相位，走架构页时落通用会话），MUST NOT 强制单一入口。非白名单相位遇到「模型或契约该改」的需求 SHALL 把需求写进产物（design / tasks）并停止写入尝试，MUST NOT 尝试绕过。
- **通路 B 的边界（软约束，非写入面强制）**：会话知识 SHALL 要求「禁止修改架构目录之外的文件（源码 / 配置 / 脚本 / 域外文档一律不改，用户要求亦不越界；生成物重生成除外）」，但写入面 MUST NOT 为该约束设硬隔离——该缺口 SHALL 在能力 spec 中如实留痕，MUST NOT 被表述为「会话只能改模型」。
- **生成物同权但有专用写工具**：生成物只剩 `.i.rs` / `.i.ts` 两类，SHALL 有专用写工具 `archi_contract(action = "generate")`——它是生成物的 **canonical** 入口；`write` / `edit` 手改生成物仍**零写前校验**、仍只有事后兜底（零 diff 门 + 契约面板），会话知识仍要求「MUST NOT 手改生成物」。两模型写工具的落点恒为 `element_path(fqn)`（**无 `file` 参数**），射程 MUST NOT 扩到生成物；`archi_contract` 的写盘射程 MUST NOT 扩到模型或契约（其 `bootstrap` 动作零写盘）。
- **手写接口面有一处显式写前校验（唯一例外）**：`write` / `edit` 落 `<archi_models_dir>/**/<叶段>.schema.json` 时 SHALL 先过接口校验（坏文本 `Err` 零落盘，见 `desktop-agent-execution`「`write` / `edit` 的接口定义写闸」）。该例外 MUST NOT 被读成写权护栏或保护面：它只判「文件级自洽」，与谁能写无关；手改通路对**其余一切文件**（含 `.i.*` / 模型 TOML / 普通源码）仍零预校验。

#### Scenario: worktree 内直改模型成功（白名单相位）

- **WHEN** agent 在 `dev-design/executor` 会话中用 `write` 新建 `<archi_dir>/models/Backend/Core/Billing.toml`，或用 `edit` 修改既有元素 toml 的 `summary` 行
- **THEN** 写入成功（会话级锁未在位、内置锁面零命中、无额外校验插口）；随后读取面解析出该改动，主仓模型零变化

#### Scenario: 白名单外相位写模型被拒

- **WHEN** `implement/executor` / `code-review/evaluator` / `dev-design/evaluator` 会话对 `<archi_dir>/models/**/*.toml` 调用 `write` 或 `edit`
- **THEN** 拒绝串含路径、工具名、指路（写进 design / tasks 并停止写入，或改用架构页会话）与「不要改用其他命令或工具尝试绕过」；run 不中断、文件零变化

#### Scenario: 白名单外相位写契约资产被拒

- **WHEN** `implement/executor` 会话对 `<archi_dir>/models/<分层…>/<叶段>.md` 调用 `write` / `edit`
- **THEN** 一律拒绝（同一相位锁串——模型 toml 与契约 md 同目录同锁，单模板覆盖两者，携路径与 `%t`、补救路径、不绕过）；run 不中断、文件零变化；同一会话写 `.i.*` 仍放行（锁面只到 `models/**`）

#### Scenario: 主仓直改模型成功（架构页）

- **WHEN** agent 在架构页通用会话（`cwd = null` → 主仓根）内用 `write` / `edit` 改 `<archi_dir>/models/**/*.toml`（或同域的 `.md`）
- **THEN** 写入落在主仓该文件（会话级锁未在位、内置锁面零命中、无额外校验插口）；随后同 workspace 的 `archi_detail` 与画布取数读到该改动，改动保持未提交由用户 `git diff` 评审

#### Scenario: 手写接口面是唯一预校验面

- **WHEN** 分别以 `write` 落一份坏 `.schema.json`、一份坏模型 `*.toml`
- **THEN** 第一者 `Err` 零落盘（写闸）；后两者原样落盘、由读取面 / 零 diff 门报错（写前零校验不变）

#### Scenario: 生成物只两类且有专用写工具

- **WHEN** 审查写纪律文本与生成物清单
- **THEN** 只点名 `.i.rs` / `.i.ts` 两类；`.schema.json` 被表述为**手写真相**（走 `write` / `edit` + 写闸），MUST NOT 与两类并列；两类生成物的 canonical 入口为 `archi_contract(action = "generate")`，且文中零 `archi_generate` 旧名

#### Scenario: 写坏模型不阻断写盘（手改面）

- **WHEN** agent 用 `write` / `edit`（不是写工具）写出语法错的模型文件（白名单相位或通路 B）
- **THEN** 写盘成功；随后 `archi_detail` / 画布数据返回结构诊断（`is_error` / 停摆态）且进程不 panic；收口时 `archi_preclose` 读数含该结构错

#### Scenario: 写工具面不可产出坏文本

- **WHEN** 以任何合法入参调用 `archi_element` / `archi_relation`，并构造一个会渲染出诊断的边界（如 `apis = [""]` / 非法 `path` 形态）
- **THEN** 一律 `Err` 且**零落盘**（自证链在交文本之前拦下），盘上字节零变化；该失败语义不得被表述为「与手改面相同」

#### Scenario: 两入口并存且无第三条通路

- **WHEN** 审查执行面工具清单与写模型入口
- **THEN** 写模型恰有两个入口（专用写工具 canonical / `write`+`edit` second path），工具面在写权相位下发两个模型写工具且在非写权相位零下发；MUST NOT 存在第三条通路（如独立 IPC 写命令或画布写入口，含任何 `archi_sort` 一类手动排序入口）；`archi_contract` MUST NOT 被计为写模型入口（它只写两类生成物，`bootstrap` 零写盘）

#### Scenario: 手改与写面对文件序的分工可辨

- **WHEN** 审查本 requirement 的手改出口表格行与两条「文件序边界」；随后用 `edit` 把某元素的 `[[relation]]` 搬到元素表之前，再调一次 `archi_element` 改该元素的 `summary`
- **THEN** 本条把边界表述为「批量整理 / 手动归位」并写明 section 序由写面维持；section 序违例不产生结构诊断（`relationNotOwned` 判归属、不判顺序）；`archi_element` 写回后 `[[relation]]` 归位到元素表之后，响应内零 `reordered` 字段

### Requirement: 架构会话的系统知识注入

`source = "archi"` 会话与 **change 臂的三写权相位**（proposal / dev-design / code-analyze 的 executor）SHALL 注入同一段架构会话知识到 `SessionInjections.preamble`，内容 SHALL 覆盖以下**七段**（**协议换面**：三资产分工的资产②从 schema.json 换成原生协议文件；`x-` 面五项枚举退役）：

- **三资产分工（C）**：模型 TOML 答「谁在谁的里面、谁依赖谁」（拓扑）；**协议文件**（`<入口主干>.i.rs` / `.i.ts`，**手写真相**，地址由 TOML `api` 三态给出：省略 = 由 `entry` 派生 / `"none"` = 尚未定义 / 路径 = 显式地址）答「跨过这条边时接触面长什么样」；`<叶段>.md`（`<archi_models_dir>/<分层目录…>/`，与元素 toml 同目录伴生）答「跨 api 的模块知识」（理由）。**协议写法是语言原生**：Rust `trait Ops`（非 `pub`、`#[allow(dead_code, async_fn_in_trait)]`；签名只写一次——方法默认体单行转发 `super::` 同名实现，async 直接写 `async fn`）+ 空 `impl Ops for () {}` 见证 + `#[path = "<入口主干>.i.rs"] pub mod api_gen;`；TS `export declare function/const/class`（成员 `public`、constructor 不写 `public`）+ `Promise<T>`（不可 `declare async`）+ `satisfies typeof apiGen.<名>` 见证 + `import type * as apiGen`。**红线**：协议 `use`/`import` 只指向别的元素的协议文件（+ std / 外部类型库）；名字必须在 relation `apis ∪ types`；协议 MUST NOT `use` 实现文件（见证的 `super::…` 是路径引用）。**`<叶段>.schema.json` 已退役**（`x-function` / `x-class` / `$ref` / `$defs` 等 schema 词汇零命中）；文档以跨 api 视角写业务功能与注意事项、不按单个接口叙事；**过度设计 = 回答自己不该回答的那个问题**：文档不列接口、不写协议语法、协议不写理由（模块级）、TOML 不造空元素。**文档是产品面**——架构页「文档」段直接渲染给用户读。
- **模块文档要点（C）**：五类内容（定位与功能 / 环境背景 / 模块内共识 / 关键状态、枚举与配置 / 特殊场景：条件 → 反应）；段名与段数自定、有则写无则省，不为凑类造内容。单个 api 的语义与约束写进协议的文档注释（Rust `///` / 参数用行内 `//`）；文档写业务功能与注意事项、跨 api 语义 / 默认值 / 迁移条件，不写协议语法（`trait Ops` / `export declare` 写法 / 写闸 / 头注释块 / 对账）。
- **拓扑 / 登记两层**：逐字沿用（拓扑 = 人的决策；登记簿 = 代码与磁盘事实：`path` / `entry` / 关系名 `apis` / `types`，**`api` 三态是登记字段**；关系方向 = `from` 依赖 `to`；判据一句话：该字段的值能不能从代码或磁盘事实里读出来？能 ⇒ 登记簿；不能 ⇒ 拓扑；元素身份是 FQN、目录只是布局；`summary` 一句话定位、`desc` 关系原因）。
- **设计顺序（C）**：跨相位先拓扑（边界与依赖）→ 再接触面（协议声明）→ 最后理由（模块文档）；三者 MUST NOT 倒置。
- **三条不可越界（C）**：① **文档不列接口**——导出名 / 签名 / 类型形状 / 协议写法的唯一持有者是协议文件（文档也不写协议语法）；历史 `api-*` fence 是遗留内容（读面不读、清理中），MUST NOT 新增；② **协议不写理由（模块级）**——文档注释写单个声明的调用语义、边界与失败条件，MUST NOT 写实现细节、MUST NOT 复述签名；**schema 词汇（`x-` 面五项 / `$ref` / `$defs`）已退役，零命中**；③ **TOML 不造空元素**——每个元素至少一条接触面（`path` / 边 / 导出）。
- **工具面（A/B，指路；按可用面分层）**：字段面、键形、缺省、值域、祖先与落点全部由工具承担——MUST NOT 凭记忆手拼 TOML。**全相位读四件**（`archi_search` / `archi_detail` / `archi_resolve` / `archi_check`）；**两格例外**（`archi_trace` / `archi_contract`）只在登记与接触面的写权会话下发（`archi_contract` 的动作只有 `format`）；写两件（`archi_element` / `archi_relation`，参数面即字段清单、坏文本零落盘）；**冷启动**：无模型（`models/` 无 toml）→ `archi_element(upsert, 单段 FQN, kind)`；**探索顺序**：文件或目录 → `archi_resolve`；已知模块 → `archi_detail`；追依赖或影响 → `archi_trace`；哪里违反判据 → `archi_check`；协议格式化 → `archi_contract`。**读法**：协议看声明即定义、不必整读；文档正文必须整读（MUST NOT 用 grep / offset 拼凑）；**可用性**：工具面以本会话实际下发为准；**手改出口（永久内容）**：工具表达不了的才手改 TOML（物理边界 = 批量整理 / 手动归位），改完必须 `archi_detail` 自查；**协议头注释块由 `archi_contract(format)` 维护、MUST NOT 手改**（该句限定在已下发该工具的会话）。自检纪律：改完 `archi_check` 非空即逐条修；`config.json` 管 `ignore` / `exclude`——`ignore` 条目必填 `checks`（元素级写 `element`、成对写 `from` + `to`，`reason` 必填）。**协议文件是手写真相，无生成物**；架构域索引 MUST NOT 再被提及。
- **留给判断 + 兼容（C）**：`kind` 选哪个、`path` 覆盖到哪、`entry` 取哪个入口、`api` 取哪一态、元素之间是否真有依赖——没有机械答案；**纯分层容器用 `composite`**；**协议留白（无对外约定）就写 `api = "none"`（零判据）；`api` 省略则由 `entry` 派生地址**；**协议地址可派生而 i 文件不在盘 = `apiMissing`（warn），两者不同**；旧元素可能仍把接口写在 `.md` 的 `api-*` fence 里——读面不读，接口一律写协议文件，MUST NOT 往 `.md` 新增 fence。

两条工程约束与下列纪律仍适用：

- `kind` 的值域 SHALL 由工具面承载（参数 `description`）；`api` 三态语义以散文句进骨架（省略 / `"none"` / 路径），骨架 MUST NOT 写值域行；键形与字段形态 MUST NOT 进骨架；结构诊断全量词表 MUST NOT 进知识文本。**文件序不进骨架**。
- `entry` / `doc` / `apis` MUST NOT 进任何值域词表（开放集）；`entry` 的 `"none"` 字面量与「repo 相对 + 源扩展名」要求属工具面纪律句。
- **`path` / `entry` 的语义句 MUST 在骨架内**（逐字沿用）；`api` 三态语义句 MUST 在骨架内。
- **协议词汇的枚举 MUST 逐名进骨架，判据面的事实 MUST NOT 进骨架**：`x-` 面五项枚举**已退役**（不再逐名列出）；协议的三条约定的名字（`Ops` / `impl Ops for ()` / `#[path] mod api_gen`）是**协议词汇**，SHALL 在骨架内逐名列出；判据档位与检查点知识 MUST NOT 进骨架。
- **体量锚（本变更重测）**：骨架与全文的字节门限 SHALL 按改写后的**重测值**同批冻结（测量口径沿用 `lf_bytes(trim_end)`）；两处精确 `assert_eq!` 与三处门限文案同批更新。超限 SHALL 压缩同段冗余表述，MUST NOT 删除三资产分工 / 模块文档要点 / 拓扑登记 / 设计顺序 / 手改出口 / 留给判断任一。
- **尽力增强、不炸 run**、**单条 System**：逐字沿用。

#### Scenario: 七段结构在骨架内可指认

- **WHEN** 审查骨架 md 的分段
- **THEN** 恰含七段语义：三资产分工（含「文档是产品面」与原生协议三约定）、模块文档要点、拓扑 / 登记两层、设计顺序、三条不可越界、工具面（全相位读四件 + 两格例外 + 写两件 + 探索顺序 + 读法 + 可用性 + 手改出口 + 自检纪律）、留给判断 + 兼容（`api` 三态与留白 ≠ 缺失）；MUST NOT 出现语法教学段

#### Scenario: schema 词汇零残留且协议约定逐名在场

- **WHEN** 对骨架做机械检查
- **THEN** `x-function` / `x-class` / `x-common` / `x-constructor` / `x-static` / `$ref` / `$defs` / `.schema.json` / `bootstrap` / `generate` 全零命中；`Ops` / `impl Ops for ()` / `#[path]` / `export declare` / `satisfies typeof apiGen` 逐名在场；零示例 TOML 围栏、零 `[element.` 前缀、零字段值域行、零结构诊断词

#### Scenario: 三条不可越界逐条在场（协议版）

- **WHEN** 对骨架做关键词断言
- **THEN** 「文档不列接口」/「MUST NOT 复述签名」/「TOML 不造空元素」三条各至少一处；「文档不列接口」句含「导出名 / 签名 / 类型形状」；协议句含「模块级」与「失败条件」；TOML 句含「`path` / 边 / 导出」；「`api = "none"`」与「不要编造导出」在场；「历史 fence 读面不读、MUST NOT 新增」在场

#### Scenario: 手改出口是永久内容

- **WHEN** 审查骨架「工具面」段的最后一句
- **THEN** 该句含三要素：①「工具表达不了的才手改」的适用边界；②「改完必须自查」（点名 `archi_detail`）；③ 坏模型由读取面报错（带 `file:line`）；MUST NOT 被表述为过渡措施或待删项；且句内不含「重排」一类已被写面接管的动作

#### Scenario: 值域迁到工具面而非丢弃

- **WHEN** 分别审查骨架与两写工具的 `parameters`
- **THEN** 骨架零值域行；`kind` 三值语义在枚举描述内逐值在场；`api` 的三态语义在 `archi_element.api` 的 `description` 内逐值在场（`ApiStatus::ALL` 已退役，描述为散文字面）；`entry` / `doc` 仍不入值域词表

#### Scenario: 拼装失败降级

- **WHEN** 知识拼装路径出现异常（派生产物不可用）
- **THEN** 装配结果为 `preamble = None`，session 照常发起、run 正常推进，MUST NOT 抛装配错误；收口前自检照常装配

#### Scenario: 自检纪律与可见性在知识中可指认

- **WHEN** 检查知识文本内容
- **THEN** 同时含「改完可调 `archi_check` 取读数并按条修」「写工具坏了 / 手改写坏 → 结构诊断经 `archi_detail` 带 `file:line`」「协议头注释块由 `archi_contract(format)` 维护、MUST NOT 手改（**仅已下发该工具的会话**）」「协议看声明即定义、文档正文必须整读」「工具面以本会话实际下发为准」五条；零「既有命令」死指代、零 `<>` 占位符

#### Scenario: 体量与目录方位实测

- **WHEN** 取 `knowledge()` 输出与骨架字节
- **THEN** 骨架与全文各不超过**重测后冻结**的门限，且重测值被两处精确断言冻结；四数与三处文案同批更新；程序追加段恰含**一段**目录方位（`<archi_models_rel_dir>`：元素 toml 与 `<叶段>.md` 同目录伴生），零契约索引串，骨架零目录字面量

#### Scenario: 知识 config 句两键且 checks 必填

- **WHEN** 检查骨架「工具面」段的 `config.json` 句与知识全文
- **THEN** 句含 `` `config.json` ``、`` `ignore` / `exclude` ``、`checks` 必填（缺 `checks` 即非法）、两形态（元素级写 `element` / 成对写 `from` + `to`）与 `reason` 必填；`pathRules` 与 `archi-ignore-next-line` 在知识全文（骨架 + 派生段）零命中；体量四数（两处精确 `assert_eq!` + 两门限）按改写后新实测同批重冻

#### Scenario: 判据面事实不进骨架

- **WHEN** 审查骨架全文
- **THEN** 零「构造通路」/「至少一条」一类跨元素判据表述；零四原则 / 零「元素有代码 ⇒ error」/ 零相位表；工具名 `archi_check` 只作为工具名出现；字节门限按重测值同批冻结

#### Scenario: 拓扑 / 登记的可读出判据在场

- **WHEN** 对骨架做关键词断言
- **THEN** 含「该字段的值能不能从代码或磁盘事实里读出来」的同义句，且逐项点名两类归属（拓扑：元素 / `kind` / 层级 / 关系方向与 `desc` / `summary` / `metadata`；登记：`path` / `entry` / 关系上选用的名字）；含「关系方向 = `from` 依赖 `to`」「`apis` = 跨边使用的导出名 / `types` = 跨边引用的类型名」「元素身份是 FQN」「`summary` 一句话定位 / `desc` 关系原因」；含「先拓扑 → 再接触面 → 最后理由」的跨相位顺序句

#### Scenario: 工具面按可用面分层（两格例外）

- **WHEN** 审查骨架「工具面」段的工具名与归属表述
- **THEN** 全相位只读四件与两件写工具逐名在场；`archi_trace` / `archi_contract` 只以「两格例外」措辞出现（限定在登记与接触面的写权会话），含「本会话未下发者即不属本相位，MUST NOT 调用」的自我定位句；`archi_contract` 处只提 `format`（`bootstrap` / `generate` 零命中）；`archi_scaffold` / `archi_api` 零命中

#### Scenario: 知识文本三值与无索引

- **WHEN** 取架构会话知识文本并检查封闭词汇与遗留概念
- **THEN** 含 `kind` 三值语义与 `api` 三态语义（省略 / `"none"` / 路径）；`domain` / `INDEX.toml` / `archi_scaffold` / `archi_api` / `ApiStatus` 零命中；结构诊断全量词表不出现

### Requirement: archi 写工具面（元素 upsert / delete 与关系 upsert / delete）

SDK 引擎 SHALL 提供两个专用**写**工具：`archi_element`（元素 upsert / delete，可内联出边）与 `archi_relation`（单条关系 upsert / delete）。执行体 SHALL 在 `sdk/archi_tool.rs` 的 `ArchiContext`（第六、七臂），与只读工具共用同一 per-turn 上下文与同一 `cap_result` 上限单点：

```jsonc
{ "name": "archi_element",
  "action":   "必填，封闭二值：upsert / delete",
  "element":  "必填，元素完整 FQN",
  "kind":     "enum ← ElementKind::ALL；新建必填，已存在时省略（给了即 ElementAlreadyExists）",
  "api":      "string（三态）：省略 = 由 entry 派生协议默认地址；\"none\" = 显式标记尚未定义 i 文件；repo 相对源文件路径 = 显式协议地址（须落在 path 内）；null = 清键",
  "path":     "string[]（不传 = 不动；空数组 = 清键）",
  "entry":    "string | null（null = 清键）", "doc": "string | null",
  "summary":  "string | null", "metadata": "object<string,string>（空对象 = 清键）",
  "relations": "[{ to（必填）, desc?, apis?, types?, action? }]（缺省 action = upsert，另一值 delete）",
  "expect":   "sha256:<hex>（可选：目标文件当前内容哈希；省略 = 不校验）" }
```

- **落点不带参数**：新建元素恒落 `element_path(fqn)` 派生路径（`models/<FQN 段链去叶段>/<叶段>.toml`）、既有元素落其声明文件；`file` / `create` / `cascade` 三键自 `parameters` 面退役（零命中）。
- **`api` 由枚举换三态字符串**：`ApiStatus::ALL` 退休；参数 `description` SHALL 以散文列出三态（省略 / `"none"` / 路径）与形态约束（repo 相对 + 源扩展名 + 须在 `path` 内），MUST NOT 再引 `declared`；值域派生（`action` / `kind` / `relations[].action`）不变、`api` 不再进派生词表（开放三态由散文承载）。
- **写面反馈（warnings）随动**：六条 warnings 的 `apiUnexpected` 判「`api = "none"` 而协议 i 文件在盘」、`duplicatePath` 增「重复的协议地址」、`docMissing` 尾句换协议 / `format`（详见 `desktop-archi-model`「写面反馈判据」）。
- **删除语义**：`action = delete` 恒为真删文件（阻塞只看子元素与入边——出边随文件同生共死）；`cascade` 参数退役。
- **其余逐字沿用**：三态字段语义（省略 = 不动 / null = 清键 / 有值 = 设值）、乐观锁 `expect`、`archi_relation` 的单条边语义与 `apis` / `types` 只写名字、坏文本零落盘、`Err` 面文案；`reordered` 随规范化报告退役。

#### Scenario: 两写工具在册且档位与下发面对齐

- **WHEN** 审查挂载清单与三个写权装配面的 definitions
- **THEN** `archi_element` / `archi_relation` 均在册且 `ToolTier::Write` / `ToolExec::Archi`；`(proposal, executor)` / `(dev-design, executor)` / `(code-analyze, executor)` / `source = "archi"` 四处 definitions 含两者，`RunStarted.tools` 逐名一致；`(implement, executor)` / `(dev-design, evaluator)` / `(code-analyze, evaluator)` / `explore` / `debug` 零下发且调用被成员校验拒绝（`default` 档下写权相位调用亦被档位拒绝——与 `write` 同款）
- **AND** 五只读工具的档位归属（`ToolTier::Read`）与各自下发面按新矩阵逐格成立

#### Scenario: 元素 upsert 走通工具面

- **WHEN** 调 `archi_element { action: "upsert", element: "Backend.Core.Billing", kind: "module", path: ["./src-tauri/crates/core/billing/src/"], summary: "计费域" }`
- **THEN** 元素文件 `models/Backend/Core/Billing.toml` 新建（表头 `# Backend.Core.Billing`，字段按 `kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 规范序），响应含 `created = true`、`changed` 覆盖给予的字段、`file` 为该派生路径、`hash` 为新值、键面零 `reordered`；再以同值调一次 ⇒ `created = false`、`changed = []`、盘上字节零变化

#### Scenario: 内联出边与独立关系工具等价

- **WHEN** 对同一 `(from, to)` 分别用 `archi_element { relations: [{ to: X, desc: "…", apis: ["A"], types: ["T"] }] }` 与 `archi_relation { action: "upsert", from, to, desc: "…", apis: ["A"], types: ["T"] }`
- **THEN** 两者产出的模型文本**逐字节相同**（同一 `apply_*`）；`relations` 四计数与入参数组长度守恒；两边响应内均零 `reordered` 字段

#### Scenario: 删除真删文件且阻塞只看子元素与入边

- **WHEN** 分别对「有子元素」「有入边（别文件 `B.toml` 里有 `B → A`）」「无子无入边、只有出边」的元素调 `archi_element { action: "delete" }`
- **THEN** 前两者 `Err`（`DeleteHasChildren` / `DeleteHasRelations`——后者判据句为「被入边引用」），**零落盘**；第三者 `Ok`：该元素 toml 被真删（出边随文件消失）、响应 `hash = null`、`file` 为被删文件路径、`created = false`、`changed = []`；空目录保留

#### Scenario: 值域与上限在入参面即拒

- **WHEN** 分别以 `action: "patch"` / `kind: "service"` / `api: "partial"` / `relations: [{ to: X, action: "keep" }]` / 超过八行上限的任一字段（含 `relations[].types` 33 项、单名 129 字符）调用两工具；并审查 `archi_element` 的 `parameters`
- **THEN** 一律 `Err` 且**零落盘**；值域错误点名该参数的合法值（由 `ALL` 派生），上限错误点名字段与上限值；`default` 档下更早由档位拒绝；`file` / `create` / `cascade` 三键在 `parameters` 内零命中

#### Scenario: 描述面四件事齐备且不教算法

- **WHEN** 取两工具的 `description`
- **THEN** 各含「坏文本不可产出」「`expect` / `hash` 闭环」「删除 = 真删文件（阻塞只看子元素与入边）」「落点自动派生（无 `file` / `create`）」四组要点；零字段形态示例（`kind = ` / `[[relation]]` / `path = [` / `metadata = {`）、零规范序算法描述（不含「DFS」「`position`」「`ArrayOfTables`」一类实现词）、零 `archi_scaffold` 指路、零 `cascade` / `reordered` 措辞

#### Scenario: api 三态经写工具落盘

- **WHEN** 依次经 `archi_element(upsert)` 写 `api = "none"`、`api = "./packages/desktop/x.i.rs"`、`api = null`（清键）
- **THEN** 三次写回后模型分别为 `api = "none"` / 该路径 / 省略（`null` 投影）；写 `api = "declared"` ⇒ 写面 `Err`（`invalidValue` 并列三态），盘上字节零变化；`api` 的 `description` 中 `declared` 零命中

#### Scenario: 写面 warnings 随三态

- **WHEN** 经 `archi_element` 把某元素 `api` 设为 `"none"` 而其派生协议地址上 `x.i.rs` 在盘；另一次把两元素 `api` 写同值
- **THEN** 前者的 warnings 含一条 `apiUnexpected`（warn）；后者含一条 `duplicatePath`（warn，message 含「重复的协议地址」并点名双方 FQN）；两次其余 warnings 语义不变

#### Scenario: 参数面与值域派生

- **WHEN** 审查 `mount.rs` 的 `archi_element` 参数面与 `mount_test.rs` 断言
- **THEN** `api` 参数描述列出三态与形态约束（`"none"` / 路径 / 省略）；`ElementKind::ALL` / 两处二值词表派生不变；`ApiStatus` 在源码与测试内零命中；`file` / `create` / `cascade` 零命中

### Requirement: 写工具的响应体与错误面契约

两个写工具的输出 SHALL 走**三通道**（`Err` 阻塞零落盘 / `warnings` 已落盘有未阻断事实 / `changed` 幂等凭据），MUST NOT 增设 `hints` 一类第二通道（拆开后模型可能只看 message 不看 hint）：

```jsonc
{ "warnings": [ … ],                                   // 恒在场；空数组 = 无异常
  "action": "upsert", "element": "Backend.Core.Billing",
  "file": ".dev-team/architecture/models/Backend/Core/Billing.toml",
  "hash": "sha256:9c2e…",                              // 写后新值 = 下一次 expect；删除时为 null
  "created": true, "changed": ["kind", "summary"],
  "relations": { "created": 1, "updated": 0, "deleted": 1, "unchanged": 2 },
  "counts": { "elements": 1, "relations": 3 },         // 本文件（重解析结果）
  "model":  { "elements": 56, "relations": 129 } }     // 全模型（前值 ± 增量）
```

- **`warnings` 恒在场**：`archi_element` 的判据与降噪不变式归 `desktop-archi-model`「写面反馈判据（六条 warnings 与降噪不变式）」；本工具只负责把它序列化进响应（`kind` / `severity` / `message` 三字段，`kind` 与 `severity` MUST NOT 在此另作裁剪或重定档）。**判据集是六条，第 6 条的 `kind` 为 `duplicatePath`**——同一判据在写面与装载期共用一个诊断词；工具面 MUST NOT 硬编码 kind 白名单，`warnings[].kind` 的取值面因此横跨三套封闭词汇（`DiagnosticKind` / `ArchiDriftKind` / `ArchiApiFindingKind`）。**档位分叉显式在此登记**：同一个 `duplicatePath` 在写面是 `warn`（只提示）、在装载期是**结构化诊断**（整图停摆、读面 `is_error`；报告面落在 `model.structuralErrors`）——这是「此刻能不能改模型」的设计选择，不是本工具的缺陷；工具 MUST NOT 为对齐装载期而把写面档位改成 `error`。`archi_relation` 的 `warnings` SHALL 恒为空数组。**写入序规范化 MUST NOT 新增 warning 条目**（它不是判据）。
- **`changed`**：`action = upsert` 时 SHALL 为**参数面字段名的子集**（实际变化的字段；空数组 = 字段零变化）；`action = delete` 时为空数组。`archi_relation` 的 `changed` SHALL 为 `desc` / `apis` / `types` 的子集。**`changed` 空 ⇔ 盘上字节零变化**（section 序归一让「changed 空而字节变化」不再存在）。
- **`reordered` 已退役**：响应与回执内 MUST NOT 再出现 `reordered` / `moved` / `blocks` 字段（`Reorder` 结构删除，见 `desktop-archi-model`「模型写回原语族」）。
- **`archi_relation` 的响应是薄形**：`{ warnings（恒空数组）, action, from, to, file, hash, created, changed }`——**键面恰八项**；MUST NOT 携带 `relations` 四计数与 `counts` / `model`（一次写只动一条边，计数另经 `archi_resolve.model` 取，不为一行数据付全量重解析）。
- **`relations` 四计数**：`created + updated + deleted + unchanged` SHALL 恒等于入参 `relations` 数组长度（可直接断言的守恒式）；未给 `relations` 时四项皆 `0`（字段不省略）。
- **`counts` / `model`**：`counts` SHALL 等于写后该文件的重解析计数，`model` SHALL 等于全模型计数（前值 ± 本次增量），两者 MUST NOT 独立于重解析结果另算。**删除臂**：`hash = null`、`file` = 被删文件路径、`created = false`、`changed = []`、`counts = { elements: 0, relations: 0 }`、`model` = 前值 −1 元素 −该文件 `[[relation]]` 条数；其余键恒在场。
- **`hash`**：写回成功时 SHALL 与 `drift::file_hash` 同一函数产出、同一 `sha256:` 前缀——与 `expect` 可互喂（连续两次写同一文件零额外读）；删除成功时为 `null`（没有写后内容可哈希）。
- **响应不含元素 / 关系全文**（要看现状用 `archi_detail`）；不含协议正文。
- **成功响应永不触达截断**：`warnings` ≤ 7 条 × ≤200 B + 其余计数与短串 ⇒ 结构上界 ≈ 4 KB ≪ `MAX_RESULT_BYTES`（50 000）。故**不设键序断言**——`serde_json` 未开 `preserve_order`；真正需要体量纪律的是 `Err`（见下）。

**错误面分层**（判据一律来自既有单点，MUST NOT 另立词汇）：

| 层 | 场景 | 承载 |
|---|---|---|
| E1 入参 | `action` / `element` / `relations[].to` 缺失或空、四处封闭值域、**八行上限** | 执行体显式检查（`ok_or_else` 形态），文案点名参数与合法值 |
| E2 前置读数 | 模型已有结构诊断（含 `outsidePath` / `duplicatePath` / `misfiledElement` / `relationNotOwned` / `multipleElementsInFile`） | `dto::graph_diagnostics_error` 的**全量形**（MUST NOT 为写工具另写第二份诊断渲染） |
| E3 语义 | 祖先缺失 / 端点不存在 / 删除有子或入边 / `kind × path` 冲突 / 批量三条 | `EditError`（`EditErrorKind` + 事实段） |
| E4 删除 | 元素 / 关系（含内联 `delete`）不存在 | `EditError`（附候选或现有出边） |
| E5 自证 | 渲染后仍有诊断 / 回读不等 | `EditError` + **零落盘** + 「这是工具缺陷」语义 |
| E6 并发 | `expect` 与当前文件哈希不等 | `EditError`（expect / 当前双值 + 两条出路） |

- **原 E4 落点层随自动寻址退役**：落点由 FQN 派生，无「`file` 不在模型目录一级 / 无 `create` 而目标文件缺席 / 目录缺席且 `create = false`」三臂——`TargetInvalid` 变体删除，`EditErrorKind` 恰 **20** 值（见 `desktop-archi-model`「模型写回原语族」）。
- **四条硬纪律**：① 第一行自足（`Err` 含 `重试：` / `下一步：` / `改用 <工具名>` 之一，或含可复制 JSON 参数片段）；② 字面与词表同源（诊断词不译中文）；③ 不猜（给候选不代选）；④ 一次报全（MUST NOT 首错短路）。**序违例不在任何一层**——规范化没有 `Err` 臂，E1–E6 六层与 `EditErrorKind` 的 20 值面逐字不变。
- **入参上限是软提示 + 硬闸两段**：八行上限 SHALL 同时进 schema（模型侧提示：FQN ≤256 / `path` ≤32 项 × ≤1024 / `metadata` ≤32 项（键 ≤64、值 ≤512）/ `relations` ≤64 / `relations[].apis` · `relations[].types` 条数不设上限、单项 ≤128 / `summary`·`desc` ≤512 / `entry`·`doc` ≤1024）与执行体 E1 检查；两处数字 SHALL 取自**同一组常量**（MUST NOT 各写一份）。`apis` / `types` 的条数不设上限：schema 不出 `maxItems`，E1 不做项数检查，单项长度仍受 ≤128 约束；`file` 参数已退役（不在上限表内）。

#### Scenario: 三通道可辨

- **WHEN** 分别以「写坏模型」「只改 `summary` 的合法 upsert」「与现状同值的 upsert」「指向不存在关系的内联 `delete`」调用 `archi_element`
- **THEN** 依次为：`Err` 携诊断清单（零落盘）/ `warnings = []` 且 `changed = ["summary"]` / 幂等（`changed = []`、盘上字节零变化）/ `Err` 列出同 `from` 的现有出边（零落盘）

#### Scenario: 降噪不变式在工具面成立

- **WHEN** 对 `api = declared` 且契约 md 缺失的元素分别调「只改 `summary`」与「改 `path`」两次 upsert
- **THEN** 前者 `warnings = []`；后者 `warnings` 含 `path` 诱发的条目；两次的 `warnings[].kind` 恒为三套既有词汇集的 `as_str` 之一（`DiagnosticKind` / `ArchiDriftKind` / `ArchiApiFindingKind`），severity 与判据面单点同值；响应内零 `reordered` 字段

#### Scenario: 写面提示与装载期停摆分叉

- **WHEN** 对某元素 upsert 一条与另一元素同根的 `path`，随后对该模型取一次读面（`archi_detail` 或 `archi_check`）
- **THEN** 工具响应 `warnings` 含一条 `kind = "duplicatePath"` / `severity = "warn"`，响应其余键（`hash` / `changed` / `counts` / `model`）照常在位；读面命中同 `kind` 的结构诊断（`elements` / `relations` 清空、`is_error` 为真、`message` 含「重复的根」并点名双方 FQN）——两处同 `kind` 不同面，工具面 MUST NOT 因装载期停摆而改写 `severity`

#### Scenario: 四计数守恒与幂等

- **WHEN** 一次 upsert 传入三条 `relations`（一条新建、一条改 `desc`、一条 `delete`），再一次以完全相同的参数重放
- **THEN** 首次 `relations = { created: 1, updated: 1, deleted: 1, unchanged: 0 }`（四者之和 = 3）且 `changed` 非空；重放时该边已不存在或值已相同 ⇒ 逐项按实计（`unchanged` 吸收），四者之和仍 = 3，`changed = []`，盘上字节零变化

#### Scenario: 成功响应体量与计数可对拍

- **WHEN** 取任一成功响应并序列化，随后对该文件重解析、并以 `archi_resolve` 取模型面读数
- **THEN** 响应长度 < `MAX_RESULT_BYTES`；`counts` 与文件重解析计数相等；`model` 与 `archi_resolve` 的 `model.elements` / `model.relations` 逐值相等（`archi_check` 已不出这两个计数）

#### Scenario: Err 第一行自足且值域点名

- **WHEN** 以非法 `action` 与过期 `expect` 分别调用
- **THEN** 前者文案点名合法值（`upsert` / `delete`）与参数名；后者给 expect / 当前双值并含两条出路之一（`重试：` 或「省略 expect 直接覆盖」）；两例均零落盘

#### Scenario: 删除响应 hash 为 null

- **WHEN** 对一个无子且无入边的叶元素调 `archi_element { action: "delete" }`
- **THEN** 响应 `hash = null`、`file` 为被删文件路径、`created = false`、`changed = []`、`counts = { elements: 0, relations: 0 }`、`model` 为前值 −1 元素 −该文件关系数；键面不含 `reordered`；盘上该文件已不存在、空目录保留

#### Scenario: 依赖清单条数不设上限

- **WHEN** 对一条关系写入 100 项 `apis` 或 `types`（两处参数面各试一次）
- **THEN** `archi_element` 的内联 `relations[]` 与 `archi_relation` 均照常落盘（schema 无 `maxItems`、E1 不做项数检查）；单项仍受 ≤128 字符约束，超长单项与非法元素照常 `Err` 且零落盘

### Requirement: 冷启动建模型（无模型目录的首元素写面）

没有模型（`models/` 目录缺席或无 `*.toml`）的 workspace 是合法冷启动态——无模型工作区 SHALL 经写面建模型走出冷启动：`archi_element` 在落点父目录缺席时 SHALL 自动建出目录并新建文件（`commit` 在 `write_atomic` 之前 `create_dir_all` 目标文件父目录；`create` 开关随自动寻址退役）：

- **建出范围与落点**：目录建出 SHALL 发生在写工具的落盘单点处（`commit` 在 `write_atomic` 之前 `create_dir_all` 目标文件父目录），只建到目标文件父目录一级、不越根；落点 = `element_path(fqn)`（首元素单段 FQN ⇒ `<archi_models_dir>/<FQN>.toml`，且 `<archi_models_dir>` 自身缺席时 `create_dir_all` 建出）；`sdk/atomic.rs::write_atomic` 的「父目录缺失即 `Err`」纪律 MUST NOT 改动（壳层配置写面语义不变，`src/commands/atomic_test.rs` 的两条断言保持绿）。
- **`create` 开关退役**：新建 = `element_path(fqn)` 的文件不存在 ∧ FQN 不在模型；`create_dir_all` 恒在位，无「缺 `create` 即拒」臂（`TargetInvalid` 变体删）。
- **建目录失败**：`create_dir_all` 失败 SHALL 以 `Err` 返回，文案点名「目录创建失败（路径）：错误」（对齐生成物写面的文案族），MUST NOT 退到「写入临时文件失败」。
- **冷启动首元素的形态约束**：首个元素只能单段 FQN（无父）+ `kind` 必填——多段 FQN 先撞 `ParentMissing`（祖先须显式声明，MUST NOT 自动补声明祖先）；首元素落点可推（`models/<FQN>.toml`），无需任何 `file` 参数。
- **保护闸与写权面零变化（锁面 glob 换面）**：`ProtectRules::evaluate_target`（纯字符串判定、不碰盘）判据与文案族不变；`model_write_lock` 的锁面 glob 为单条 `**/{archi_models_rel_dir}/**`；建目录不新增规则、不开新写权口子——谁有权写模型 = 谁有权建目录。
- **warnings 不阻断**：冷启动的 `warnings` 不拦写入（`docMissing` 文案指向 `archi_contract(action = "format")`；首个 `package` 无 path 的 `noPath` 提示是既有文案）。
- **知识 / 描述随动**：`archi-knowledge.md` 冷启动句 = `archi_element(upsert, 单段 FQN, kind)`（见「架构会话的系统知识注入」）；`archi_element` 描述含落点自动派生语义（见「archi 写工具面」）。

#### Scenario: 目录缺席冷启动成功

- **WHEN** 在 `models/` 目录不存在的根上调用 `archi_element { action: "upsert", element: "Backend", kind: "package" }`
- **THEN** 调用 `Ok`：`models/Backend.toml` 落盘（表头 `# Backend` + `[element."Backend"]` / `kind = "package"`）、响应 `created = true`、`file` 为派生路径、`hash` 为新值；`warnings` 不阻断（含 `docMissing`；`noPath` 属既有文案）

#### Scenario: 多段 FQN 无父仍拒

- **WHEN** 冷启动（目录缺席或空模型）以多段 FQN 无父（`Backend.Core`）调用 `archi_element { action: "upsert", kind: "module" }`
- **THEN** `Err` `ParentMissing`（祖先须显式声明，MUST NOT 自动补声明祖先）——冷启动首元素只能单段 FQN + `kind`

#### Scenario: 建目录失败文案点名

- **WHEN** `models/` 目录因权限 / 只读盘建不出来
- **THEN** 返回 `Err`，文案含「目录创建失败（路径）：错误」形态（错误串来自 `create_dir_all`），MUST NOT 落为「写入临时文件失败」

#### Scenario: write_atomic 与壳层语义零变化

- **WHEN** 审查 `sdk/atomic.rs::write_atomic` 与壳层 `src/commands/atomic` 的差异
- **THEN** `write_atomic` 的「父目录缺失即 `Err`」语义逐字不变（`src/commands/atomic_test.rs` 的两条断言保持绿）；建目录只在 `archi_tool.rs::commit` 内、`write_atomic` 调用之前发生；保护闸（`ProtectRules`）与写权锁判据零改动

#### Scenario: 空模型目录（在但为空）行为不变

- **WHEN** `models/` 目录在但为空（零 `*.toml`），以单段 FQN + `kind` 调用 `archi_element`
- **THEN** 照常 `Ok`（既有行为）；空模型是合法起点，零诊断不拦截

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/infra/agent/src/sdk/archi_tool.rs` | 写工具执行体（改） | `archi_element` 参数面删 `file` / `create` / `cascade` 三键；响应去 `reordered`；删除臂 `hash = null`、`file` = 被删文件；`commit` 增 remove 分支（`evaluate_target` → `fs::remove_file`，不删空目录）；`write_atomic` 路径不变（`create_dir_all` 在先） |
| `crates/infra/agent/src/sdk/mount.rs` | 工具描述面（改） | `archi_element` / `archi_relation` 描述：去 `cascade` / `reordered` / `file` / `create` 句；写「删除 = 真删文件（阻塞只看子元素与入边）」「落点自动派生」 |
| `crates/infra/agent/src/archi-knowledge.md` | 知识骨架（改） | 冷启动句改 `archi_element(upsert, 单段 FQN, kind)`；其余七段与体量门限按重测值冻结 |
| `crates/infra/agent/src/archi_knowledge.rs` | 知识拼装（改） | 程序追加段目录方位两段并一段（`<archi_models_rel_dir>`）；`archi_graph_model_rel_dir` / `archi_graph_rel_dir` 消费零命中 |
| `crates/infra/agent/src/compose.rs` | 装配（改） | `model_write_lock` 挂锁格由两条并**一条**（`**/{archi_models_rel_dir}/**`），reason 取单模板（`session_lock_template()`）；契约模板 `contract_lock_template()` 与两串并立条款退役 |
| `crates/infra/agent/src/sdk/preclose.rs` | 收口自检（改） | `touched` 前缀数组由两前缀并为一（`models/**`） |
| `crates/infra/agent/src/sdk/protect/reason.rs` | 拒串模板（改） | 单模板四要素（② 改「架构模型与契约资产在本会话相位不可写」）；契约专用模板删除 |

### API: 两个写工具的入参 / 出参面

| 项 | 变化 | 描述 |
|---|---|---|
| `archi_element` 入参 | 删三键 | `file` / `create` / `cascade` 自 `parameters` 退役；其余键面与上限逐字不变 |
| `archi_element` / `archi_relation` 出参 | 改形 | 去 `reordered`；删除臂 `hash = null`；`archi_relation` 键面八项（`warnings` / `action` / `from` / `to` / `file` / `hash` / `created` / `changed`） |
| `warnings[]` | 零改动 | 六条判据与降噪不变式仍归 `desktop-archi-model` |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 只读四件 + 两格例外 | `archi_detail` / `archi_search` / `archi_resolve` / `archi_check` / `archi_trace` / `archi_contract` 签名与语义逐字不变 |
| 注入矩阵与档位 | `(phase, role)` 矩阵成员与 `ToolTier` 归属零改动；`preamble` 判据（`model_write_lock == None`）零改动 |
