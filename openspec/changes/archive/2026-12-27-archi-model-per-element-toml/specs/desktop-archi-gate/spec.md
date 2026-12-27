# desktop-archi-gate（delta）

## MODIFIED Requirements

### Requirement: 门禁输入口径与观察根

门禁的检查输入 SHALL 与 run 的执行根严格同源，且**三处挂载点口径完全相同**（无模式分叉）：

- **root**：SHALL 为 run 的 exec root（有 worktree 时 `detail.worktree`，legacy change 为主仓根）——模型与源码同根读盘，MUST NOT 混根。initialize 表头同守本条（其 `Clean` 步已把 worktree 恢复为基线态，故观察根即基线快照）。
- **变更集（本变更撤线）**：检查 MUST NOT 取变更集——`steps.rs` 的 `ArchiCheck` 臂零 `change_edit_set` 调用、零 `ArchiveVcsPort` 触碰。「变更集取数失败即步失败」这一失败面随之消失（它是由模式轴引入的，不是判定语义的一部分）。
- **扫描面**：全仓扫描（遍历 + 排除约定见 desktop-archi-drift「扫描范围与测试文件排除正交」），归属面覆盖全部 `path` 非空元素（元素 `gate` 字段已退役，不参与匹配，见 desktop-archi-drift「三类漂移与定级只看引入方」）。
- **模型**：SHALL 读同一 root 下的架构模型（`<archi_dir>/models/**/*.toml`——与契约文档同目录伴生，递归收面；`graph/model` 不再被读）；模型不存在即 `skipped`（不阻断），模型结构错即不通过（阻断）——三处挂载同一口径。
- **不读工作区配置**：本步 MUST NOT 读 `.dev-team/config.json`（不含 `tests[]` 扩展名矩阵、不含 `static_analysis`）；扫描排除与豁免只来自架构域配置（见 desktop-archi-drift「架构域看护配置」）。
- **成本锚**：单次全仓检查 release 构建 p95 ≤ 3 s（本仓 432 可扫文件）；该步在三处挂载上各跑一次，总开销由相位粒度决定（每相位至多一次，无重试以外的重复——重试属 `FeedbackLoop` 的既有语义）。

#### Scenario: worktree 根下模型与源码同根

- **WHEN** 某 change 有 worktree，其模型被本 change 修改过，跑 implement 相位门禁
- **THEN** 检查读到的是 worktree 内的模型与 worktree 内的源码；主仓模型与源码零读取

#### Scenario: 工作区配置零读取

- **WHEN** 审查 `crates/infra/archi` 与门禁链路的配置读取面
- **THEN** 零 `config` crate 依赖、零 `tests[]` / `static_analysis` 读取；`desktop-workspace-config` 的 `KNOWN_KEYS` 与 schema 镜像零变化

#### Scenario: 零 vcs 触碰

- **WHEN** 在三处挂载中的任一处跑本步
- **THEN** `change_edit_set` 零调用、`changed` 概念不存在、报告无 `mode` / `base` / `changedFiles` 三键；即便 git 不可达，该步也不因取数失败而失败

#### Scenario: 模型缺席与结构错的两臂

- **WHEN** 观察根下无 `models/**/*.toml`；另一根有模型但含一条结构错
- **THEN** 前者 `status = skipped`、步 `passed` 且 detail 为「未检查（无模型）」；后者步 `failed`（`error` 档 / 结构错），`Terminal` 臂停 run、`FeedbackLoop` 臂进反馈边

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/archi/src/drift/mod.rs` | 输入模型收面 | `check` 的模型读面换 `models/**/*.toml`（见 desktop-archi-drift）；门禁 runner 代码零改动（「门禁零改动」裁决） |

### CLI / Component: 零改动面

| 项 | 描述 |
|---|---|
| 三处挂载点与 `ArchiCheck` 步 | 签名 / 结论语义 / 反馈边逐字不变（「门禁零改动」裁决） |
