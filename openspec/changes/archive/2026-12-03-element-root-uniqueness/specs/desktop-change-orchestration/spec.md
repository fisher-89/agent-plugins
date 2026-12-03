# desktop-change-orchestration Specification（delta: element-root-uniqueness）

## Purpose

本 delta 只改一处：`ApiGenerate` 步的**失败成因**多一支——渲染前置闸的「元素根重复」。步的 port 四件、写盘单点、零产出语义、幂等、装配面、fault 收敛、反馈边预算**逐字保留**。

- **为什么必须写进本 spec**：`ApiGenerate` 步是生成前置闸在变更流程里的唯一落点（dev-design / code-analyze 的 executor 之后、evaluator 之前）。重复根在这里表现为 `workspace_render` 的 `Err` ⇒ 步的诊断串非空 ⇒ 反馈边把「改模型」这句话送回**还能改模型的会话**——这是「检查点 ⊂ 写权窗口」在生成面上的同一条纪律。
- **处置口径必须点名**：这支失败的修法与前一支（写闸拒收）方向相反——写闸失败改的是契约资产，元素根重复改的是**模型**。两句话都落在同一反馈文本里，故必须在 spec 里分开写。

## MODIFIED Requirements

### Requirement: ApiGenerate 步接线与确定性生成

Walker SHALL 执行契约生成步（`StepNode::ApiGenerate` / `ToolCommand::ApiGenerate`，相位序列见 `desktop-workflow-write-face`「相位定义有序 step 序列与 artifact 清单」），语义为**契约冻结之后机械生成一轮生成物**：evaluator 因此看到新鲜生成物，下游开相时生成物已就位（requirement 的 `implement` 与 test-only 的 `test-gen` 均无模型 / 契约写权，相位锁不许它们生成）。dev-design 与 code-analyze 两相位 SHALL 各在自己的 executor 之后、evaluator 之前声明本步（test-only 无 dev-design，code-analyze 是契约作者）。本步 MUST NOT 被当作门禁：它不判 `passed` 的检查结论、不代写 fail `phase_log`、不触发决策分叉。

- **port 四件**：`orchestration::port` SHALL 定义 `ToolCommand::ApiGenerate { change_id }`、`ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome)`、`struct ArtifactGenerateOutcome { written: Vec<String>, unchanged: Vec<String>, diagnostics: Vec<String>, fault: Option<RunFault> }`（repo 相对 POSIX 串 + 诊断行，**MUST NOT 出线**：不进 IPC、不进 `RunUpdate` / `RunNodeRecord`、不改 `bindings.ts`，与 `RunFault` 同口径），以及**独立** `trait ArtifactGenerateRunner`。MUST NOT 把生成塞进 `ArchiCheckRunner`——一个 runner 一件事，且那是只读判定、这是写盘动作。
- **写盘单点与零第二份实现**：runner 实现 SHALL 委托 `archi::api::workspace_render`（渲染，纯读、零写盘、零 spawn）+ `api_artifacts::write_artifacts`（唯一写盘单点）。orchestration 侧 MUST NOT 重实现渲染 / 比对 / 写盘，MUST NOT 出现第二份 `fs::write` 生成物，MUST NOT 新增第三方依赖（`infra/archi` 已具备 `archi` 与 `foundation`）。
- **fault 先于结论**（沿用「执行面归因 RunFault 与门禁步分派」的两条收敛语义）：`fault = Stopped` ⇒ 节点 `stopped` + `Terminal::stopped`；`fault = Environment(…)` ⇒ 节点 `failed` + `Terminal::failed`，零 WorkerAgent 会话、零反馈边计数、零 `phase_next` 分叉。
- **失败走定向反馈边**：`diagnostics` 非空 ⇒ 诊断注入**同一 executor 会话**、反馈计数 +1；超 `ARCHI_FEEDBACK_LIMIT`（3，与 implement 的 archi-check 同源常量）⇒ 升格相位 fail。成功（含 `written` 与 `unchanged` 皆空 = 零产出）⇒ 步 `passed`。**成因三类，处置两个方向**：① 写闸拒收（接口定义过不了写闸）与 ② IO 失败 —— 改**契约资产**；③ **元素根重复**（渲染前置闸 `workspace_render` 的 `Err`，见 `desktop-archi-api`「元素根唯一（生成前置闸）」）—— 改**模型**（改其中一侧的 `path` 或显式声明 `entry`），MUST NOT 改契约来迁就。三类的分支判据 MUST NOT 在本层重新判定：`workspace_render` 的 `ApiError::message()` 与写闸诊断串都是现成的透明度，runner 只把它们折进 `diagnostics`。
- **零产出是成功**：接口面留白、未写 `.schema.json`、入口未解析（目录型根未声明 `entry` 且候选全不落盘）⇒ `written` / `unchanged` 皆空、步 `passed`，MUST NOT 以 `Err` 或 fail 表达（口径同 `desktop-archi-agent`「archi_generate 生成物工具」）。
- **幂等**：同一契约连跑两次，第二次全部进 `unchanged`（写盘幂等语义归 `write_artifacts`，本步 MUST NOT 另实现一次比对）。
- **装配面**：`LocalToolSteps` SHALL 增 `generate` 字段（构造入参 +1）并在 `execute()` 内分派；shell 装配 SHALL 注入 infra 侧实现。runner 缺席（生产不可达）SHALL 以显式 `Err` 收场，MUST NOT 静默成功、MUST NOT panic。

#### Scenario: 生成成功且第二次幂等

- **WHEN** 在 `(dev-design, executor)` 或 `(code-analyze, executor)` 之后执行同一相位的 `ApiGenerate` 步两次（契约两次之间未变）
- **THEN** 第一次 `written` 与盘上实际变化一一对应、步 `passed`；第二次 `written` 为空、目标全进 `unchanged`、步仍 `passed`；两次期间未变化生成物的 `mtime` 不变

#### Scenario: 生成失败注回同一会话

- **WHEN** 接口文件过不了写闸（诊断非空）第 1 次与第 4 次
- **THEN** 前三次诊断注入同一 executor 会话（反馈计数逐次 +1、无新会话），第 4 次升格相位 fail（`ARCHI_FEEDBACK_LIMIT = 3`）；生成 / 检查之间不出现第二次写盘实现

#### Scenario: 元素根重复同样走反馈边且指路改模型

- **WHEN** 模型含一处重复元素根（两元素归一后同 `path`），在 `(dev-design, executor)` 之后执行该步
- **THEN** `diagnostics` 含「元素根重复（共 N 处）」与两侧 FQN、注入**同一** executor 会话（反馈计数 +1、无新会话）、磁盘零变化；文本的处置指向「改模型」而非「改契约」；`fault = None`（不是环境错误）

#### Scenario: 停止与环境错误各自可辨

- **WHEN** 生成过程中用户停止（`fault = Stopped`），以及 runner 以 `fault = Environment(…)` 收场
- **THEN** 前者节点 `stopped`、run 收敛 `Terminal::stopped`（MUST NOT 显为失败）；后者节点 `failed`、run 收敛 `Terminal::failed`，零会话、零反馈边计数、零决策分叉

#### Scenario: 零产出记成功

- **WHEN** 对「接口面留白」与「入口未解析（目录型根、未声明 `entry`、候选全不落盘）」两类元素执行该步
- **THEN** 步 `passed`、`written` 与 `unchanged` 皆空、磁盘零变化；evaluator 步照常执行（零产出不阻断相位）

#### Scenario: 装配缺席不静默成功

- **WHEN** runner 未装配（构造缺席）时执行该步
- **THEN** 返回显式 `Err`（文案点名装配缺失）、零写盘、进程不 panic、run 不静默推进

## Module Contract

### Function: `packages/desktop/src-tauri/crates/infra/archi/src/runner.rs`（生成步执行体）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArtifactGenerateRunner` 实现 | 零改动（`Err` → `diagnostics` 的折叠不变） | `workspace_render` 的 `Err` 折进 `diagnostics` 的既有路径不变；元素根重复因此**自动**走反馈边，MUST NOT 为它新增 `fault` 变体或专支 |
| `api_artifacts::write_artifacts` | 零改动 | 唯一写盘单点；闸在渲染侧，写盘侧零条件 |

### API: 步与 port（零形态变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `ToolCommand::ApiGenerate` / `ArtifactGenerateOutcome` | 零改动 | 四字段（`written` / `unchanged` / `diagnostics` / `fault`）与不出线口径逐字不变 |
| `ArtifactGenerateRunner` port | 零改动 | 签名、装配（`LocalToolSteps` 的 `generate` 字段）与「runner 缺席即显式 `Err`」逐字不变 |
| `DESIGN_STEPS` / `CODE_ANALYZE_STEPS`（`phase_table.rs`） | 零改动 | 本步位置（executor 之后、evaluator 之前）与步数逐字不变 |
| 决策 prompt / `allowed_backtrack_phases` | 零改动 | 回退白名单不因新增失败成因扩集；「元素根重复」的处置指向由反馈文本承载（`diagnostics` 透传） |

### CLI / 语料

| 项 | 变化 | 描述 |
|---|---|---|
| `.../infra/archi/src/*_test.rs`（生成步侧） | 语料（新增） | 重复根模型下该步 `diagnostics` 非空、注入同一会话、磁盘零变化；既有「写闸拒收三次后升格」「零产出记成功」「fault 两臂」逐字保留 |
| `.../crates/core/orchestration/src/walker_test.rs` | 零改动 | 生成步的分派与透传断言逐字不变（本层零文案） |
| `desktop-workflow-write-face` 的步序列语料 | 零改动 | 步数、`on_fail` 与 `StepNode` 词汇零变化 |
