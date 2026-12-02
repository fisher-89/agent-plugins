# desktop-archi-contract-panel Specification（delta: archi-assets-phase-responsibility）

## Purpose

`api::enabled` 退役 ⇒ `archi_api_check` 的出参去掉 `enabled` 一个字段；「接口面是否启用」这一呈现轴随之消失，冷启动态改由**判据轴**（`schemaMissing` / `docMissing` 读数，来自 `archi_drift`）表达。生成物轴（三类差异）与两轴并列的形状、判定单源、路径串口径、错误面**逐字保留**。

## MODIFIED Requirements

### Requirement: 检查命令契约（archi_api_check）

后端 SHALL 提供一条**零写入**的检查命令 `archi_api_check(root: String) -> Result<ArchiApiCheck, String>`，出参 SHALL 为「生成物新鲜度」一条轴的完整事实：

| 字段 | 类型 | 语义 |
|---|---|---|
| `meta` | `ArchiApiMeta` | 生成载元：`toolVersion`（生成器 crate 版本）+ `commonDigest`（映射规则资产摘要 `sha256:<hex>`，渲染侧截前 12 位）；取自 `api::meta()`，MUST NOT 在命令层重算摘要 |
| `mismatched` | `Vec<String>` | 内容不符：文件在盘但字节与渲染结果不同 |
| `orphaned` | `Vec<String>` | 应删未删：盘上存在、命名符合生成物判据、不在应生成集 |
| `missing` | `Vec<String>` | 应生成未生成 |

- **`enabled` 字段退役（本变更唯一的出参变化）**：`api::enabled` 删除后「接口面是否启用」这一概念不存在——判据面与命令面都不再有该前置，全部 `path` 非空元素恒参与。同步三条后果：① 出参字段面由五键收为**四键**（`meta` + 三列）；② **冷启动态不再经本命令表达**——「还没有任何接口定义」由判据轴的 `schemaMissing` 读数呈现（`archi_drift` 的 `apiFindings`），本命令只回答「生成物新鲜度」；③ 前端 MUST NOT 再按 `enabled` 分支，也 MUST NOT 在命令层补一份「有没有 schema」的判断。
- **应生成集只剩三类**：`INDEX.toml` / `.i.rs` / `.i.ts`。`<叶段>.schema.json` MUST NOT 进应生成集（它是手写真相），因此 MUST NOT 出现在 `mismatched` / `orphaned` / `missing` 任一列——收面漏改的症状是「13 份手写文件全进 `orphaned`」（全红而不是少一条）。
- **薄包装形态**：命令 SHALL 为薄包装（`check_root` → 调 `core/archi` 领域函数 → 映射错误），领域装配在 `archi_api_check_inner(root: &Path)` 内以便离 Tauri 测试；命令层 MUST NOT 承载渲染、比对或路径归一。
- **零写盘零 spawn**：命令 MUST NOT 创建 / 覆盖 / 删除任何文件，MUST NOT 派生进程，MUST NOT 引入 watch 或轮询。
- **三类差异即生成预览**：三列合起来 SHALL 恰好是「点生成会写什么」的完整清单（内容不符的会被覆盖、缺失的会被创建、孤儿不会被删）——面板据此先看清单再点生成。
- **零 schema 时仍照跑**：没有任何元素的 `<叶段>.schema.json` 在盘时命令 SHALL 返回 `Ok`（而非 `Err` 或空壳），三类差异照实计算——此时应生成集只含 `INDEX.toml`，故 `missing` 通常就是那一条（其落点为 `<archi_graph_dir>/INDEX.toml`）；MUST NOT 返回全空的伪造结果让面板无从呈现冷启动态。
- **路径串口径**：三列元素 SHALL 为 repo 相对 POSIX 串（剥 `root` 前缀、`\` → `/`、去前导 `./`），经 `archi::display` 单点产出；MUST NOT 在命令层或前端另写一份归一。
- **错误面**：空白 / 不可读 / 非目录 root、模型结构诊断非空、接口文件非法（任意一份 schema 装载校验失败）SHALL 以 `Result<T, String>` 的 `Err` 返回且零部分结果（沿既有命令面口径；`ApiError::message()` 透传原文，MUST NOT 包装、MUST NOT 补默认值）。
- **出线形状**：`ArchiApiCheck` / `ArchiApiMeta` SHALL 带 `specta::Type` 与 `serde(rename_all = "camelCase")`，字段序即声明序，经 `bindings:export` 生成到 `bindings.ts` / `bindings.zod.ts`；MUST NOT 手写前端类型镜像。本变更的绑定差异恰为 `ArchiApiCheck.enabled` 离场（另加报告侧 `observations` / `ArchiObservationKind` 离场与 `ArchiDriftKind` 两新值，见 `desktop-archi-drift` 的 delta），`bindings:export` 幂等。
- **`meta` 只带两项**：`ArchiApiMeta` SHALL 只含 `toolVersion` / `commonDigest`——`ApiMeta` 的 `schemaUri` / `common` 规则表 MUST NOT 出线。

#### Scenario: 零写盘且三类差异齐备

- **WHEN** 在本仓根分别于调用前后对工作树取字节快照并调用 `archi_api_check`
- **THEN** 两次快照完全相同；出参三列按「内容不符 / 应删未删 / 应生成未生成」分别列出条目（零差异时为三个空数组），`meta.toolVersion` 与生成器 crate 版本一致；出参**无 `enabled` 键**

#### Scenario: 冷启动态照实报告

- **WHEN** 观察根的 `graph/model/` 含六个 `NN-<域>.toml`、`models/` 含一份 `notes.md` 与一份反查不中任何元素的 `*.schema.json`，且没有任何元素的 schema 在盘
- **THEN** 命令返回 `Ok`；`missing` 含 `<archi_graph_dir>/INDEX.toml` 一条（应生成集仅含索引），`mismatched` / `orphaned` 依盘上实况列出；MUST NOT 返回 `Err`、MUST NOT 返回全空的伪造结果；「接口面未就位」的结论由判据轴的 `schemaMissing` 给出（不在本命令的字段面里）

#### Scenario: 手写接口文件不进三列

- **WHEN** 手改一份 `<叶段>.schema.json`（合法改动）后调用 `archi_api_check`
- **THEN** 三列中该文件零出现（既不 `mismatched` 也不 `orphaned`）；`.i.rs` / `.i.ts` / `INDEX.toml` 的随动差异（若有）照实列出

#### Scenario: 结构错与非法接口一律 Err

- **WHEN** 模型含任一结构诊断后调用该命令，或把某份 schema 改成不可装载
- **THEN** 命令返回 `Err`（文案点名成因），三列不出线；磁盘字节零变化

#### Scenario: 三条路径串同源

- **WHEN** 审查出参三列的串形态与 `archi::display` 的输出
- **THEN** 逐条相等（反斜杠归一为 `/`、无前导 `./`、无绝对路径）；`orphaned` / `mismatched` 里出现的契约资产串形如 `.dev-team/architecture/models/<分层目录…>/<叶段>.schema.json`、索引串形如 `.dev-team/architecture/graph/INDEX.toml`；源码内零第二份「strip 前缀」实现

#### Scenario: 前端零 enabled 分支

- **WHEN** 审查契约面板与元素信息面板的取数面
- **THEN** 两处零 `enabled` 读取、零「接口面未启用」文案分支；冷启动态的呈现来自同一份 `archi_drift` 报告的 `schemaMissing` / `docMissing` 条目（零二次 invoke、零重算判据）

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `packages/desktop/src-tauri/src/commands/archi/mod.rs` | 命令面薄包装 | `archi_api_check` / `archi_api_check_inner` 出参去 `enabled`；`meta` + 三列字段面与路径归一逐字不变 |
| `crates/core/archi/src/dto.rs` | 出参 DTO | `ArchiApiCheck` 删 `enabled`（五键 → 四键）；`ArchiApiMeta` 与其余 DTO 零改动 |
| `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx` | 生成物轴呈现 | 去 `enabled` 分支；冷启动态改由判据轴（`schemaMissing` / `docMissing`）呈现 |
| `packages/desktop/src-tauri/src/bindings/mod_test.rs` | 出线清单 | `ArchiApiCheck` 字段面四键；`DTO_TYPES` 清单零增删（`enabled` 是字段不是类型） |

### 模块增量：enabled 字段退役（archi-assets-phase-responsibility）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArchiApiCheck.enabled` | 删除 | 出参五键 → 四键；冷启动态由判据轴承担 |
| 「`enabled = false` 仍照跑」 | 改口 | 改为「零 schema 时仍照跑」——`Ok` 与三类差异的计算口径逐字不变，只是不再有一个布尔位描述它 |
| 判定单源与两轴并列 | 零改动 | 两轴（判据轴 / 生成物轴）仍各取一条命令的产物、零重算、零二次 invoke；生成轴的写盘单点与 `archi_api_generate` 契约逐字不变 |
