# desktop-write-protection Specification（delta: archi-model-path-entry）

## Purpose

相位锁的「锁面范围」表删去 `graph/INDEX.toml` 一行（文件已删除），并明确 `graph/` 一级不再有「生成物例外」需要登记。锁面四项变三项（模型目录 / 契约资产 / 其余子树），政策、规则序、fail-closed 方向与两份拒串逐字不变；同批把 `compose.rs` 的锁面 doc 从「三类生成物（含索引）」换面为两类（纯措辞随动，判定零改动）。

## MODIFIED Requirements

### Requirement: 会话级写入禁区（相位锁）

保护面 SHALL 支持**会话级**规则（第三来源），用于表达「按相位条件」的写入禁区；本变更在该面上落一条**架构模型 + 契约资产相位锁**：

- **政策（绝对命题）**：架构模型（`<archi_dir>/graph/model/**`）与**契约资产**（`<archi_dir>/models/**`）可写 ⟺ ① 架构页通用会话（`source = "archi"`）∨ ② (`source = "change"` ∧ `phase ∈ {proposal, dev-design, code-analyze}` ∧ `role = executor`)。其余一切会话锁定——**含 `dev-design/evaluator` / `code-analyze/evaluator`**（白名单按 `(phase, role)` 而非 phase）与 `explore` / `debug`。`code-analyze` 是 test-only 工作流无 `dev-design` 时的契约作者，与 `proposal` / `dev-design` 同权。
- **载体**：会话规则的来源 SHALL 为 `SessionInjections.protect`（装配层从 provenance 派生，规则 glob 由 `foundation::layout` 的架构域派生族给出，`core` 不解释路径语义）；`ProtectRules` SHALL 以 `with_session(Option<Vec<SessionProtectRule>>)` 追加（`load` 的签名与「唯一 IO 点」语义逐字不变）。挂锁格 SHALL 为**两条**规则（模型声明目录 + 契约资产目录），不挂锁格仍为 `None`。
- **规则序**：**内置（`config.json`）→ 会话（相位锁）→ 用户（自选）**，首个命中即定，MUST NOT 拼接多条 reason。会话规则排在用户之前的理由是文案：相位锁串带指路，MUST NOT 被用户自选 reason 盖掉。
- **锁面范围（本变更三项）**：
  | 路径 | 锁 | 理由 |
  |---|---|---|
  | `<archi_dir>/graph/model/**` | ✅ | 它就是「模型」 |
  | `<archi_dir>/models/**`（契约资产 md / schema） | ✅ | 契约是**手写真相**，`apiMissing` / `apiSignatureMismatch` 是唯二 `error` 档判据 ⇒「改契约迎合代码」必须结构上不可达。**代价如实记账**：实现相位一旦发现契约写错或不可实现，判据在 `implement` 内**不再可自愈**——唯一出路是 `backtrack` 回契约写权相位修订（或请用户改用架构页会话） |
  | `<archi_dir>/graph/model` 之外的 `<archi_dir>` 其它子树（`.i.rs` / `.i.ts` 生成物、`config.json`） | ❌ | 生成物与看护配置不是契约；生成物由专用工具写、配置不是模型 |

  **`<archi_dir>/graph/INDEX.toml` 行删除**：该文件已随 `INDEX.toml` 全套删除（`desktop-archi-api`），MUST NOT 在锁面表里保留「生成物例外」的空行；`graph/` 一级只住 `model/`，其写入面已由第一行覆盖。
- **判定的工具面覆盖**：本相位锁与用户规则 SHALL 对**全部写模型 / 写契约入口**生效——`write` / `edit` 按入参 `path` 判定、`bash` 按写入面提取判定（既有三路），两个 agent 模型写工具（`archi_element` / `archi_relation`）SHALL 在**落点解析之后**以解析出的目标文件过**同一** `ProtectRules`，生成物写工具（`archi_generate`）SHALL 在**写盘之前**把**每一份**应生成物过同一 `ProtectRules`。落点只有 `plan_*` 之后才知道、应生成集只有 `workspace_render` 之后才知道，故判定点可在执行体内；MUST NOT 因为「工具没有 `path` 入参」而把它判在保护射程之外。
- **fail-closed 方向**：`source_ref` 畸形 / 短段 / 未知 phase / 非 change 与 archi 来源 → **挂锁**。装配层 MUST NOT 因解析失败而放行写权。
- **拒绝文案 SHALL 分两份**：模型目录与契约目录的拒串 MUST NOT 共用一份。
  - **模型串**（既有 `SESSION_LOCK_TEMPLATE`）：四要素——① 该路径受相位锁保护并携路径与工具名（`%t`）；② 架构模型在本会话相位不可写；③ 补救路径——把需求写进 `design.md` / `tasks.md` 并停止对该路径的写入尝试，或请用户改用架构页会话直接维护；④ **不要改用其他命令或工具尝试绕过**。
  - **契约串**（`CONTRACT_LOCK_TEMPLATE`）：① 该路径受相位锁保护并携路径与工具名（`%t`）；② 接口定义（`.schema.json`）与模块文档（`.md`）在本会话相位不可写；③ **三条出路写死**——代码与契约不符时先确认哪一方对：契约对就**改代码追上它**；契约确实不可实现或写错，就停下来说明冲突、等待后续裁决；或请用户改用架构页会话直接维护；④ **不要改用其他命令或工具尝试绕过**。
- **与架构页通路零冲突**：`source = "archi"` 的会话 MUST NOT 挂会话锁。
- **不是安全边界（如实留痕）**：会话锁与内置锁同一口径——`bash` 内容级写入检测是启发式，`git stash` / `git clean` 等**批量动作**不按相位判别；`git checkout <ref> -- <path>`、重定向 / `tee` / node-inline 等**单路径**形态已被会话规则覆盖。该缺口 MUST NOT 被表述为「模型目录或契约目录在非白名单相位不可改」。

#### Scenario: 白名单相位写模型成功

- **WHEN** 以 `source = "change"`、`source_ref = <id>/dev-design/executor/2`（或 `<id>/code-analyze/executor/1`）发起会话并以 `write` / `edit` 改 `<archi_dir>/graph/model/*.toml`
- **THEN** `evaluate` 返回 `None`（会话规则缺席），写入照常执行；内置锁面仍只有工作区 `config.json` 一条

#### Scenario: 非白名单相位被拒且文案指路

- **WHEN** 以 `<id>/implement/executor/1` / `<id>/code-review/evaluator/1` / `<id>/dev-design/evaluator/1` / `<id>/code-analyze/evaluator/1` / `source = "explore"` / `source = "debug"` 发起会话并 `write` 模型文件
- **THEN** 一律拒绝；拒绝串含路径、工具名、「架构模型在本会话相位不可写」、「写进 `design.md` / `tasks.md` 并停止写入或改用架构页会话」与「不要改用其他命令或工具尝试绕过」四要素（取**模型串**）；`SystemNotice.payload.reason` 与 is_error `ToolResult.content` 为同一串

#### Scenario: 写工具在保护闸内且档位／成员校验在其前

- **WHEN** 在非白名单相位（`<id>/implement/executor/1`）以 `archi_element` 尝试写模型；另在白名单相位以同一工具写命中用户规则的落点
- **THEN** 前者零下发（成员校验先拒），执行体零调用；后者被用户规则拒绝（同族拒串、`%t` = `archi_element`），盘上字节零变化

#### Scenario: 契约资产入锁、生成物与配置不锁

- **WHEN** 以 `<id>/implement/executor/1` 会话分别写 `<archi_dir>/models/<分层…>/<叶段>.md`、同目录 `<叶段>.schema.json`、`.i.rs` / `.i.ts`、`<archi_dir>/config.json`
- **THEN** 前两者**一律拒绝**（拒串取**契约串**：携路径与 `%t`、说明「接口定义与模块文档在本会话相位不可写」、给出三条出路、「不要改用其他命令或工具尝试绕过」）；后三者放行；模型目录同轮的写入仍被拒（模型串）。两串 MUST NOT 互换、MUST NOT 拼接

#### Scenario: 索引已不在锁面表

- **WHEN** 审查锁面表的路径行与源码里的锁面 glob
- **THEN** `INDEX.toml` 零命中（文件已删，锁面表三项）；`graph/model/**` 与 `models/**` 两条规则仍在；`write` 一个已不存在的 `graph/INDEX.toml` 路径按「其余子树」放行（不属任何锁），MUST NOT 因该路径名进入模型串 / 契约串；`crates/infra/agent/src/compose.rs` 的 `model_write_lock` doc 内 `INDEX.toml` 零命中（生成物只有 `.i.rs` / `.i.ts` 两类）

#### Scenario: 挂锁格恰两条规则且文案各自单源

- **WHEN** 审查非白名单相位的 `SessionInjections.protect` 与 `sdk/protect/reason.rs`
- **THEN** 规则恰两条（`graph/model/**` + `models/**` 的派生 glob），`reason` 分别取 `session_lock_template()` 与 `contract_lock_template()`；两条模板互不相同且各自只定义一处

#### Scenario: 生成物写工具逐份判定且整批拒绝

- **WHEN** 在白名单相位、用户规则 glob 了某一份应生成物时调用 `archi_generate`
- **THEN** 该份命中即整批拒绝（其余目标零写盘），响应的 `conflicts` 携带该路径与 reason；盘上字节零变化。同一工具在无命中时正常写盘

#### Scenario: 畸形 source_ref 挂锁

- **WHEN** `source = "change"` 而 `source_ref` 缺失 / 段数不足 / phase 段不可识别，随后写模型文件
- **THEN** 挂锁并取模型串拒绝（fail-closed），MUST NOT 放行

## Module Contract

### 模块增量：锁面表去索引行（archi-model-path-entry）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/infra/agent/src/sdk/protect/**` | 会话规则装配与文案 | 锁面 glob 仍两条（`graph/model/**` + `models/**`）；`SESSION_LOCK_TEMPLATE` / `CONTRACT_LOCK_TEMPLATE` 逐字不变；`INDEX.toml` 零命中 |
| `crates/infra/agent/src/compose.rs` | 注入点 | `model_write_lock` 的派生面**零变化**（挂锁格仍两条、规则序与 fail-closed 逐字不变）；模块 doc 的「生成物（索引 `INDEX.toml` / `.i.rs` / `.i.ts`）」换面为「两类生成物（`.i.rs` / `.i.ts`）」，`INDEX.toml` 零命中 |
| `crates/core/foundation/src/layout/mod.rs` | glob 派生 | `archi_graph_model_dir` / `archi_models_dir` 派生零变化（`graph/INDEX.toml` 不再被派生） |

### API: 判定面（零改动）

| 项 | 变化 | 描述 |
|---|---|---|
| `ProtectRules::evaluate` | 零改动 | 规则序 / 首命中 / fail-closed 逐字保留 |
| 拒串（模型 / 契约） | 零改动 | 两份模板、四要素与三条出路逐字不变 |
| 锁面表 | 一行删除 | 删 `<archi_dir>/graph/INDEX.toml` 行 |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 工具面判定点 | `write` / `edit` / `bash` / 两个模型写工具 / `archi_generate` 五处判定点零改动 |
| 架构页通路 | `source = "archi"` 零改动 |
| 用户规则 / 内置锁 | 零改动 |

### 机械随动登记（实现期按行替换，不重抄 requirement）

| 位置 | 旧文 | 新文 |
|---|---|---|
| `desktop-write-protection:362` | `<archi_dir>/graph/INDEX.toml` ❌ 行 | 删除 |
| `desktop-write-protection:389` | 写 `graph/INDEX.toml` 后三者放行 | 删该路径，后两者（`.i.rs` / `.i.ts`、`config.json`）放行 |
