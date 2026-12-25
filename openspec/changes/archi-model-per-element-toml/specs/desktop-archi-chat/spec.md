# desktop-archi-chat（delta）

## MODIFIED Requirements

### Requirement: 写权落点与刷新纪律

架构页会话的工具面 SHALL 为七通用工具（含 `write` / `edit` / `bash`）叠加注入矩阵命中的 archi 工具（五只读 + 两写，名单与矩阵见 `desktop-archi-agent`「archi 工具面注入与 (phase, role) 矩阵」）：**写权落在会话里，画布仍零写入口**。

- **画布不参与**：`mode = "full"` 的画布 MUST NOT 因本能力新增任何可提交的写入口或写命令（见 `desktop-archi-canvas`「能力差异」的消歧条款）；MUST NOT 以「会话能写」为理由放宽画布，也 MUST NOT 以「画布只读」为理由禁会话写。
- **直改主仓（写面两个入口）**：agent 写模型 SHALL 直改主仓 `<archi_dir>/models/**/*.toml`（每元素一份、与 `<叶段>.md` 同目录伴生；无 worktree、无归档确认回合）：**canonical 入口是两个写工具**（`archi_element` / `archi_relation`，坏文本不可产出——渲染自证不通过即 `Err` 且零落盘，落点由 FQN 自动派生），**second path 是 `write` / `edit` 手改**（工具表达不了的才用，写坏模型仍是合法状态、由读取面报错）。两条失败语义 MUST NOT 混为一句「写入不校验」；写权通路与写入口的完整口径见 `desktop-archi-agent`「模型 = 源码（两条写入口与写纪律）」。
- **可见性**：agent 写盘后画布 MUST NOT 自动更新（零 watch 零轮询的必然推论）；用户点 `archi-refresh` 后 SHALL 见到新图，模型被写坏时 SHALL 见到停摆态诊断（`file:line` 逐条，与 agent 读取面同一份 `archi::dto` 投影）。该语义 SHALL 在面板状态行提示，MUST NOT 被当作缺陷处理。
- **零自动提交**：会话 MUST NOT 在轮收口或写盘后自动提交 / 自动归档 / 自动 `git add`；改动一律经用户 `git diff` 评审后自行处置。
- **档位**：composer 不呈档位行（`AgentInput` 缺省 `hidePermissionMode = true`），发送恒携缺省 `bypassPermissions`（与既有 `AgentInput` 一致）；静态权限三档语义零改动（`default` 档仍拒绝 `write` / `edit` / `bash` **与两写工具**），档位选择仅在显式 `hidePermissionMode = false` 的消费点可用。

#### Scenario: 直改主仓模型成功（写工具入口）

- **WHEN** 在架构面板会话中要求 agent 新增一个元素（agent 用 `archi_element` 写入派生路径 `models/<段链>/<叶段>.toml`）
- **THEN** 写入落在主仓该文件（工作区其他会话随即可读），响应含 `changed` / `counts` / `hash`（键面零 `reordered`），会话行与事件转录正常收口；画布在用户点刷新前保持旧图

#### Scenario: 手改入口仍可用

- **WHEN** 在架构面板会话中要求 agent 新建一个模型文件 `<archi_dir>/models/Backend/Core/Billing.toml`（新建用 `archi_element` 自动寻址，或直接 `write`）
- **THEN** 两条入口都可写入主仓该文件；用 `write` 手改写坏模型时写盘仍成功、随后读取面与画布呈停摆态诊断（MUST NOT 出现「写盘前被拦」的表述）

#### Scenario: 写后刷新才可见

- **WHEN** agent 已写盘但用户未点 `archi-refresh`
- **THEN** 画布不变化（无自动重取）；点刷新后呈现新图；若模型被写坏则呈 `StructureErrorPanel` 的逐条诊断

#### Scenario: 画布仍只读

- **WHEN** 在 `/architecture` 审查元素信息面板与页面源码
- **THEN** 无任何可提交的写控件、零写命令调用；面板会话的存在不改变该断言（写工具是 agent 工具，不是画布入口）

#### Scenario: 零自动提交

- **WHEN** 会话收口（`running` 由 true 变 false）
- **THEN** 无自动 `git add` / `commit` / 归档动作；工作区改动保持未提交状态等待用户评审

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/infra/agent/src/sdk/archi_tool.rs` | 写工具执行体（会话写面） | 落点自动派生、响应去 `reordered`、删除 `hash = null`（见 desktop-archi-agent「archi 写工具面」） |

### API / CLI: 零改动面

| 项 | 描述 |
|---|---|
| 画布 / 面板命令面与 `archi-refresh` 语义 | 逐字不变 |
| 会话工具面（五只读 + 两写）名单与档位 | 逐字不变 |
