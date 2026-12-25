# desktop-write-protection（delta）

## MODIFIED Requirements

### Requirement: 拒绝指令文案

命中保护时 SHALL 产出一条面向 **Agent**（首要读者，模型可见）兼可读于用户（次读者）的拒绝指令串，四类形态：

- **内置 `config.json` 规则串**：SHALL 含五要素——① 该文件受写入保护（携路径）；② 该文件是工作区配置权威、Agent 不得改写；③ 如需调整须在回复中说明「改哪个字段、改成什么、为什么」并由用户自行操作；④ 若任务无法在不改该文件的前提下完成，立即停止并通知用户；⑤ 不要改用其他命令或工具尝试绕过（所有写入路径均被拦截）。④⑤ MUST NOT 省略——`deny` 不中断 run，模型被拒后会自然换路重试（write → 重定向 → `cp` → `node -e`），这两句是掐断该链的唯一手段。
- **会话级相位锁串**：SHALL 含四要素——① 该路径受**相位锁**保护（携路径与工具名 `%t`）；② **架构模型与契约资产在本会话相位不可写**（写权白名单由装配层按相位判定，不写进文案）；③ 补救路径（把需求写进 `design.md` / `tasks.md` 并停止写入，或请用户改用架构页会话直接维护；契约与代码不符时先确认哪一方对——契约对就改代码追上它，契约确实不可实现或写错就停下述冲突等裁决）；④ 不要改用其他命令或工具尝试绕过（写入路径均走同一闸）。该模板 SHALL 单点定义在 `sdk/protect/reason.rs`（装配层取它构造规则串），MUST NOT 在装配层再抄一份文案。
- **用户规则带 `reason`**：SHALL 原样透传配置文案，并完成占位符替换——`%s` → 命中路径，`%t` → 工具名（`write` / `edit` / `bash`），全量替换所有出现。
- **用户规则无 `reason` 回落串**：SHALL 为通用串——该文件受写入保护（携路径与工具名）+ 请调整方案避免修改该文件 + 如无法规避立即停止并通知用户、不要改用其他命令绕过。
- **传递面**：拒绝串 SHALL 以单条字符串返回，由 loop 侧同时写进 `SystemNotice.payload.reason`（前端 notice 展示）与 is_error `ToolResult.content`（模型可见）；保护模块 MUST NOT 自行发事件、MUST NOT 分叉出第二套文案。
- **「中断」语义边界**：文案中的「立即停止」指模型结束本轮（正常收敛），引擎 MUST NOT 为此新增机制；相位会话停手后的收敛归编排层判定，保护模块不越界。

#### Scenario: 内置串含掐断换路链两要素

- **WHEN** 命中内置 `.dev-team/config.json` 规则
- **THEN** 拒绝串含「不要改用其他命令或工具尝试绕过」与「立即停止并通知用户」两句，且含「改哪个字段、改成什么、为什么」的用户处置指引

#### Scenario: 相位锁串四要素齐备

- **WHEN** 非白名单相位（`implement/executor`）写 `<archi_dir>/models/Backend/Core/Billing.toml`
- **THEN** 拒绝串含路径、「架构模型与契约资产在本会话相位不可写」、补救路径（`design.md` / `tasks.md` 或架构页会话）与「不要改用其他命令或工具尝试绕过」四要素；`%t` 已替换为实际工具名（`write` / `edit` / `bash` 三形态各一例）；写同目录 `<叶段>.md` 得到**同一模板**的拒串（单模板覆盖两者）

#### Scenario: 用户 reason 占位符替换

- **WHEN** 用户配置 `{ glob: "docs/**", reason: "受保护：%s（%t）不可写" }`，模型以 `bash` 写 `docs/a.md`
- **THEN** 拒绝串为该模板全文，`%s` 替换为实际路径、`%t` 替换为 `bash`（多处出现全部替换）

#### Scenario: 无 reason 回落

- **WHEN** 用户配置的规则只有 `glob` 无 `reason`，判定命中
- **THEN** 拒绝串为通用回落串（含路径与工具名 + 调整方案 + 不绕过 + 停止并通知用户）

#### Scenario: 单串双面传递

- **WHEN** 保护闸拒绝一次工具调用（内置 / 会话 / 用户三类规则各一例）
- **THEN** `SystemNotice.payload.reason` 与同 id 的 is_error `ToolResult.content` 为同一字符串，模型与用户看到同一份指令（保护模块自身零事件流出）

### Requirement: 架构域路径不在内置锁面

架构模型文件 SHALL 可被 agent 在 change 的 worktree 内、以及架构页通用会话（`desktop-archi-chat`，执行根 = 主仓根）下自由修改（模型 = 源码，见 `desktop-archi-agent`「模型 = 源码（两条写入口与写纪律）」的两条写权通路）。因此：

- **内置锁面 MUST NOT 纳入架构域路径**：`<archi_dir>/models/**`（模型 toml 与契约资产同目录伴生）与架构域配置文件 MUST NOT 进入「保护规则装配」的**内置**锁定清单。理由：内置规则是**相位无关的绝对路径 glob**（`load` → `match_path`，cwd 仅用于 bash 路径解析），在 worktree 与主仓两条通路下同样命中——一旦纳入，agent 就改不了模型；而本仓「模型可经 change worktree 随归档回合合回，也可经架构页通用会话直改主仓」的两条通路都依赖"写得进去"。
- **被禁的是「相位无关的锁」，不是「锁」**：本条的禁令**只对内置面**成立。按相位条件生效的**会话级**锁（`SessionInjections.protect` → `with_session`）不住在内置清单里，且命中范围由 provenance 决定（写权相位与架构页会话不挂锁），故它是形态而非扩充——见「会话级写入禁区（相位锁）」。MUST NOT 以本条禁令为由否决会话级相位锁，亦 MUST NOT 把会话规则搬进内置清单（搬进去即重新变成相位无关）。
- **模型文件的真正护栏是回合确认、事后评审与相位条件**：`protect` 本就不是安全边界（`bash` 可绕），它是防误触护栏；通路 A 的设计权由「回合必须人工确认」承载（归档确认面的架构变更区块，见 `desktop-change-archive`「归档入口与前置确认面」），通路 B 的设计权由事后 `git diff` 评审与手动刷新校验承载（见 `desktop-archi-chat`「写权落点与刷新纪律」），非写权相位的写权由相位锁承载——MUST NOT 由写盘前的设计质量校验承载。
- **用户显式规则的语义不变（覆盖到新写工具）**：用户若在工作区配置的 `write_protection.files` 中显式 glob 了架构域路径，规则 SHALL 照常生效（首命中即拒；但位次仍在会话规则之后）——那是用户的自选护栏，本 requirement 只禁「内置默认锁」。**该语义 SHALL 覆盖全部写模型入口**：`write` / `edit` / `bash` 与两个 agent 写工具（`archi_element` / `archi_relation`）一律走同一 `ProtectRules`（判定点见「会话级写入禁区（相位锁）」的「判定的工具面覆盖」）。
- **内置面唯一增删纪律不变**：内置清单的任何增删仍须走本能力既有「内置锁定（独立于配置解析结果）」条款；本条为**禁止扩充**的显式裁定，MUST NOT 被解读为给内置面新增条目。
- 与 `desktop-agent-execution` 的既有挂载纪律不冲突：守卫链四段顺序（成员校验 → 档位 → 沙箱 → 保护闸）、工作区根注入缝、fail-open / fail-closed 方向全部零改动（会话规则经同一 `ProtectRules` 结构参与判定，不是第五段闸）。

#### Scenario: 内置规则清单不含架构域

- **WHEN** 装配保护规则（`ProtectRules`）并审查内置锁定清单
- **THEN** 清单仍恰为工作区 `config.json` 一条（既有语义逐字不变）；不含 `models/**`、不含架构域配置文件；相位锁以**会话规则**形态出现（`with_session` 注入，不是内置第二条）

#### Scenario: worktree 内写模型按相位放行

- **WHEN** agent 在 `dev-design/executor` 的 worktree 内以 `write` / `edit` 修改 `<archi_dir>/models/**/*.toml`
- **THEN** `evaluate` 返回 `None`（未命中任何规则），写入照常执行；写入保护不产生任何拒绝串

#### Scenario: 主仓根直写模型不被拦截

- **WHEN** agent 在架构页通用会话（执行根 = 主仓根）内以 `write` / `edit` 修改主仓的 `<archi_dir>/models/**/*.toml`
- **THEN** `evaluate` 返回 `None`（未命中任何规则），写入照常执行；内置锁面仍只有工作区 `config.json` 一条（两条通路下判定一致）

#### Scenario: 用户显式规则仍生效

- **WHEN** 用户在工作区配置的 `write_protection.files` 里显式 glob 了架构域模型路径，agent 在白名单相位（无会话锁）试图写该路径
- **THEN** 按用户规则拒绝（首命中即拒，拒绝串取用户 reason）；MUST NOT 因"模型是源码"而放行

#### Scenario: 用户显式规则同样命中新写工具

- **WHEN** 同一用户规则在位，agent 在白名单相位用 `archi_element`（落点解析为被 glob 的模型文件）写模型
- **THEN** 同样拒绝（同一 `ProtectRules`、同一拒串族，`%s` 为解析出的目标路径、`%t` 为工具名）；盘上字节零变化；未命中规则的落点照常写入

### Requirement: 会话级写入禁区（相位锁）

保护面 SHALL 支持**会话级**规则（第三来源），用于表达「按相位条件」的写入禁区；本变更把锁面**合并为一条**（模型 toml 与契约 md 同目录伴生，不再可分）：

- **政策（绝对命题）**：架构模型与契约资产（同住 `<archi_dir>/models/**`——`<叶段>.toml` 与 `<叶段>.md` 同目录伴生）可写 ⟺ ① 架构页通用会话（`source = "archi"`）∨ ② change 通用会话（`source = "change"` ∧ 单段 `source_ref` = change id）∨ ③ (`source = "change"` ∧ `phase ∈ {proposal, dev-design, code-analyze}` ∧ `role = executor`)。其余一切会话锁定——**含 `dev-design/evaluator` / `code-analyze/evaluator`**（白名单按 `(phase, role)` 而非 phase）与 `explore` / `debug`。`code-analyze` 是 test-only 工作流无 `dev-design` 时的契约作者，与 `proposal` / `dev-design` 同权。
- **载体**：会话规则的来源 SHALL 为 `SessionInjections.protect`（装配层从 provenance 派生，规则 glob 由 `foundation::layout` 的架构域派生族给出，`core` 不解释路径语义）；`ProtectRules` SHALL 以 `with_session(Option<Vec<SessionProtectRule>>)` 追加（`load` 的签名与「唯一 IO 点」语义逐字不变）。挂锁格 SHALL 为**一条**规则（`**/{archi_models_rel_dir}/**`：模型 toml 与契约 md 同目录同锁），不挂锁格仍为 `None`。
- **规则序**：**内置（`config.json`）→ 会话（相位锁）→ 用户（自选）**，首个命中即定，MUST NOT 拼接多条 reason。会话规则排在用户之前的理由是文案：相位锁串带指路，MUST NOT 被用户自选 reason 盖掉。
- **锁面范围（本变更并表）**：
  | 路径 | 锁 | 理由 |
  |---|---|---|
  | `<archi_dir>/models/**`（元素 toml 与契约 md 同目录伴生） | ✅ | 模型与契约同住：删 toml = 删该元素与其出边、改 md = 改契约。契约是**手写真相**，契约判据含 `error` 档（`apiMissing` / `apiRelationMismatch` 等）⇒「改契约迎合代码」必须结构上不可达。**代价如实记账**：实现相位一旦发现契约写错或不可实现，判据在 `implement` 内**不再可自愈**——唯一出路是 `backtrack` 回契约写权相位修订（或请用户改用架构页会话） |
  | `<archi_dir>/models/**` 之外的 `<archi_dir>` 其它子树（`.i.rs` / `.i.ts` 生成物、`config.json`） | ❌ | 生成物与看护配置不是模型；生成物由专用工具写、配置不是模型 |

- **判定的工具面覆盖**：本相位锁与用户规则 SHALL 对**全部写模型 / 写契约入口**生效——`write` / `edit` 按入参 `path` 判定、`bash` 按写入面提取判定（既有三路），两个 agent 模型写工具（`archi_element` / `archi_relation`）SHALL 在**落点解析之后**以解析出的目标文件过**同一** `ProtectRules`，生成物写工具 SHALL 在**写盘之前**把**每一份**应生成物过同一 `ProtectRules`。落点只有 `plan_*` 之后才知道、应生成集只有 `workspace_render` 之后才知道，故判定点可在执行体内；MUST NOT 因为「工具没有 `path` 入参」而把它判在保护射程之外。
- **fail-closed 方向**：`source_ref` 畸形 / 短段 / 未知 phase / 非 change 与 archi 来源 → **挂锁**（唯一例外是 change 通用会话的单段 change id 形态，它走不挂锁分支且写盘由会话 cwd = worktree 约束）。装配层 MUST NOT 因解析失败而放行写权。
- **拒绝文案 SHALL 为单模板**（`SESSION_LOCK_TEMPLATE`，单点定义于 `sdk/protect/reason.rs`）：四要素——① 该路径受相位锁保护并携路径与工具名（`%t`）；② 架构模型与契约资产在本会话相位不可写；③ 补救路径（把需求写进 `design.md` / `tasks.md` 并停止对该路径的写入尝试，或请用户改用架构页会话直接维护；契约与代码不符时先确认哪一方对——契约对就改代码追上它，契约确实不可实现或写错就停下述冲突等裁决）；④ **不要改用其他命令或工具尝试绕过**。原模型串 / 契约串两份模板并立条款退役：`CONTRACT_LOCK_TEMPLATE` 删除，MUST NOT 再按路径子类分叉出第二份拒串。
- **与架构页通路零冲突**：`source = "archi"` 的会话 MUST NOT 挂会话锁；change 通用会话（单段 `source_ref`）同样不挂会话锁，读写落点由会话 cwd（worktree 执行根）决定，主仓基线不受影响。
- **不是安全边界（如实留痕）**：会话锁与内置锁同一口径——`bash` 内容级写入检测是启发式，`git stash` / `git clean` 等**批量动作**不按相位判别；`git checkout <ref> -- <path>`、重定向 / `tee` / node-inline 等**单路径**形态已被会话规则覆盖。该缺口 MUST NOT 被表述为「模型目录或契约目录在非白名单相位不可改」。

#### Scenario: 白名单相位写模型成功

- **WHEN** 以 `source = "change"`、`source_ref = <id>/dev-design/executor/2`（或 `<id>/code-analyze/executor/1`）发起会话并以 `write` / `edit` 改 `<archi_dir>/models/**/*.toml`
- **THEN** `evaluate` 返回 `None`（会话规则缺席），写入照常执行；内置锁面仍只有工作区 `config.json` 一条

#### Scenario: 非白名单相位被拒且文案指路

- **WHEN** 以 `<id>/implement/executor/1` / `<id>/code-review/evaluator/1` / `<id>/dev-design/evaluator/1` / `<id>/code-analyze/evaluator/1` / `source = "explore"` / `source = "debug"` 发起会话并 `write` 模型文件
- **THEN** 一律拒绝；拒绝串含路径、工具名、「架构模型与契约资产在本会话相位不可写」、「写进 `design.md` / `tasks.md` 并停止写入或改用架构页会话」与「不要改用其他命令或工具尝试绕过」四要素（取**相位锁串**）；`SystemNotice.payload.reason` 与 is_error `ToolResult.content` 为同一串

#### Scenario: 写工具在保护闸内且档位／成员校验在其前

- **WHEN** 在非白名单相位（`<id>/implement/executor/1`）以 `archi_element` 尝试写模型；另在白名单相位以同一工具写命中用户规则的落点
- **THEN** 前者零下发（成员校验先拒），执行体零调用；后者被用户规则拒绝（同族拒串、`%t` = `archi_element`），盘上字节零变化

#### Scenario: 模型与契约同锁同串、生成物与配置不锁

- **WHEN** 以 `<id>/implement/executor/1` 会话分别写 `<archi_dir>/models/Backend/Core/Billing.toml`、同目录 `<叶段>.md`、`.i.rs` / `.i.ts`、`<archi_dir>/config.json`
- **THEN** 前两者**一律拒绝**且取**同一份相位锁串**（单模板：携路径与 `%t`、说明模型与契约在本会话相位不可写、给出补救路径与不绕过）；后三者放行

#### Scenario: graph 目录与两条规则并立已退役

- **WHEN** 审查锁面表的路径行与源码里的锁面 glob
- **THEN** `INDEX.toml` 与 `graph/model/**` 零命中；挂锁格 glob 为单条 `**/{archi_models_rel_dir}/**`；`crates/infra/agent/src/compose.rs` 的 `model_write_lock` doc 内 `INDEX.toml` 零命中（生成物只有 `.i.rs` / `.i.ts` 两类）

#### Scenario: 挂锁格恰一条规则且文案单源

- **WHEN** 审查非白名单相位的 `SessionInjections.protect` 与 `sdk/protect/reason.rs`
- **THEN** 规则恰**一条**（`**/{archi_models_rel_dir}/**` 的派生 glob），`reason` 取 `session_lock_template()`；`contract_lock_template` 零命中、拒串模板恰一份且只定义一处

#### Scenario: 生成物写工具逐份判定且整批拒绝

- **WHEN** 在白名单相位、用户规则 glob 了某一份应生成物时调用生成物写工具
- **THEN** 该份命中即整批拒绝（其余目标零写盘），响应的 `conflicts` 携带该路径与 reason；盘上字节零变化。同一工具在无命中时正常写盘

#### Scenario: 畸形 source_ref 挂锁

- **WHEN** `source = "change"` 而 `source_ref` 缺失 / 段数不足 / phase 段不可识别，随后写模型文件
- **THEN** 挂锁并取相位锁串拒绝（fail-closed），MUST NOT 放行

#### Scenario: 单路径绕过面已被覆盖

- **WHEN** 非白名单相位以 `bash` 执行 `echo x > <archi_dir>/models/Backend/Core/03-x.toml`、`tee <…>/Billing.toml`、`node -e "require('fs').writeFileSync('<…>/Billing.toml','')"`、`git checkout HEAD -- <…>/Billing.toml`；以及 `echo '# doc' > <archi_dir>/models/Backend/Core/Billing.md`
- **THEN** 五条均被会话规则拒绝（写入面提取与批量还原的 write 三态同源；模型与契约同一相位锁串）；`git stash` 一类批量动作仍未覆盖（知性缺口留痕，见「不是安全边界」）

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/infra/agent/src/compose.rs` | 会话锁装配 | `model_write_lock(provenance)` 的 `Some` 分支由两条并**一条**（`**/{archi_models_rel_dir}/**`，reason = `session_lock_template()`）；不挂锁格与 fail-closed 方向逐字不变；`foundation::layout` 派生（零新路径字面量） |
| `crates/infra/agent/src/sdk/protect/reason.rs` | 拒串模板 | 单模板四要素（② 改「架构模型与契约资产在本会话相位不可写」；③ 并入契约侧指路）；`contract_lock_template()` 删除 |
| `crates/infra/agent/src/sdk/protect/rules.rs` | 内置清单 | 仍恰工作区 `config.json` 一条；`models/**` 与架构域配置 MUST NOT 进内置面（逐字不变） |
| `crates/infra/agent/src/sdk/protect/**` | 会话规则装配 | 锁面 glob 由两条并一条；`SESSION_LOCK_TEMPLATE` 单点 |

### API: 保护面

| 项 | 变化 | 描述 |
|---|---|---|
| `model_write_lock` | 改 | 挂锁格恰一条规则（`models/**` 派生 glob） |
| `session_lock_template` / `contract_lock_template` | 并一 | 只留会话锁单模板；契约模板退役 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 内置清单（`config.json` 一条）与 `ProtectRules` 判定链 | 逐字不变 |
| `with_session` 注入点与规则序（内置 → 会话 → 用户） | 逐字不变 |
