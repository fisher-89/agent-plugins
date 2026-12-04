# 模块定义 ⇄ 测试单元：契约优先的测试设计对齐

workflow_type: requirement

> 状态：explore，未进入 proposal。本次做阶段一 + 二（§5.1）。

## 1 概述

### 1.1 问题

测试的粒度由源码文件决定，而不是由契约模块决定。模块已有接口协议（`<叶段>.schema.json`），test-design 仍按 `path` 枚举源文件，为每个文件配一个测试章节；契约面退化成额外的 `#### 待测功能` 条目，不是测试的结构单元。

现行规则下 **per-file 产物可以全绿**——不是 Agent 违抗契约，是它在执行规则：

| 环节 | 现状 | 后果 |
|---|---|---|
| design.md | 只有文件清单，没有模块这一级 | 下游无从按模块分组 |
| test-design 4a | 「同一模块根可出现多次，每次配一个测试文件」 | 模块只是标签，章节仍是 per-file |
| evaluator T8-U1 | 「文件路径**或**模块根路径」两者同判 | per-file 判 pass |
| test-gen G1 | 「源码每个公开方法均被覆盖」 | 粒度被拉回文件 |

### 1.2 方案

在 `design.md` 的文件清单之上加一级**模块**，不属于任何模块的文件进「无归属」。测试单元由两个正交判据决定：

```
有效契约 + entry 已声明     ⇒ 模块级：schema 派生 + entry 同级测试文件
有效契约 + entry 未声明     ⇒ 文件级（schema 仍作测试面，但无落点锚）
有公共 API 表 + entry 已声明 ⇒ 模块级：公开导出
其余                        ⇒ 文件级
```

**契约面决定「测什么」，`entry` 决定「测试文件放哪」**——两者都成立才是完整的模块级测试。详见 §3.1。

### 1.3 三个词的分工（MUST NOT 混用）

| 词 | 回答 | 基数 | 来源 |
|---|---|---|---|
| `path` | 这个文件归谁 | 可多条 | 模型声明，**登记层事实** |
| `entry` | 实现从哪进 / 测试文件放哪 | 单值三态 | 模型声明 |
| FQN | 这是哪个模块（对齐键） | 唯一 | 元素身份 |

### 1.4 边界

| 不做 | 理由 |
|---|---|
| 不改 test-gen | 它读 `test-design.md` 产出，遵从设计；本次不同批（§4.1） |
| 不补 41 个 `entry` | 模型治理，独立变更；本方案只把「未声明」当一等状态（§4.2） |
| 不设计组件的接口协议 | barrel 型组件多数无 schema，属「前端契约」议题（§4.1） |
| 不新增 archi 工具 | 模型自相矛盾已在装载期停摆，evaluator 不需要冲突工具（§3.6） |
| 不改 `OwnerIndex` | 归属单点已成熟，本变更只消费 |
| 不强制 design.md 固定表形 | FQN + 入口 + 覆盖 + 修改意图是必要信息，其余 prose 自由 |

---

## 2 现状前提

以下三条是本方案的地基，**已生效、非本次变更内容**。

### 2.1 归属：二结果，`.i.*` 由 `entry` 派生

```text
owner_of(rel_path) → Element { fqn } | None
                     ① 生成物索引恒等命中（.i.<ext> 由 entry 派生）
                     ② 否则唯一最长前缀命中（path）
```

`Owner` 恰两变体，**没有第三态**。两条曾经的歧义成因都已不可达：重复根由装载期停摆拦下；跨量纲等长随「三候选并集」退役而消失（`.i.*` 不再与 `path` 比前缀）。

本仓实测：54 元素 / 48 个 `path` 非空 / 多 `path` 元素仅 `Desktop.Shell`（5 条）。

### 2.2 档位：`gate` 退出，自相矛盾是装载期停摆

档位由「判据语义类别 × 元素是否有代码」派生，**不读元素的 `gate`**。本篇依赖三条推论：

| 判据 | 原则 | 档位 | 对本篇的意义 |
|---|---|---|---|
| `pathNotFound` | P4 声明有资产无 | 恒 `warn` | 契约先行态（声明 `path`、目录未建）不误红 |
| `apiEntryMissing` | 判不了 | 恒 `warn` | **未声明 `entry` 不阻断流程**（41/48 长期存在的原因） |
| `apiMissing` / `apiSignatureMismatch` | P3 | 有代码才 `error` | 新模块的契约债恒 `warn` |

模型自相矛盾（同根 / 同入口 / 入口越界）**不产生漂移条目**，它们是装载期停摆（`duplicatePath` / `entryOutsidePath`）——那样的图构造不出来。

### 2.3 相位：四处 `ArchiCheck`

```text
dev-design    Executor → ApiGenerate → ArchiCheck(FeedbackLoop 3) → Evaluator
code-analyze  Executor → ApiGenerate → ArchiCheck(FeedbackLoop 3) → Evaluator
（另有 initialize 与 implement 两处）
```

两个契约写权相位**本相位就有 `ArchiCheck`**，且与 `ApiGenerate` 相邻——所以「给 design 加前置检查步」是重复劳动（附录 B.2）。

---

## 3 方案

### 3.1 测试单元的两个维度

```text
                          entry 已声明              entry 未声明 / "none"
有效契约（schema 有 op/类型）  模块级：schema 派生 + entry 同级   文件级（schema 仍作测试面）
有公共 API 表                模块级：公开导出           文件级
两者皆无                     文件级                    文件级
```

**契约面决定「测什么」，`entry` 决定「测试文件放哪、能不能做模块级」。** 两者独立，MUST NOT 只看一个。

`unreadable`（接口文件不可解析）/ AC 要求接口协议但缺失 ⇒ `## 不可测试项`，T11 判 fail，**不静默降级**。

> **test-design 只吃 schema，不碰 i 文件**：两份 prompt 零 `i 文件` / `.i.rs` / `generatedPath` 字样；T10 锚 schema、T11 明写生成物不归本条。i 文件是 test-gen 的事，那时入口已落盘、`generatedPath` 非 null。

### 3.2 `design.md` 的结构

```text
## 变更清单（或「被测文件」）
### 模块 Backend.Core.Notification          ← FQN：身份与对齐键
- 入口: .../notification/src/lib.rs          ← entry：落点锚（单值）
- 覆盖: .../crates/core/notification/        ← path：归属范围（可多条）
- 修改意图: 新增行为 / 修改行为 / 纯重构 / 内部实现
- 新增文件: ...
- 修改文件: ...

### 无归属
- 文件: packages/desktop/src/...
- 原因: 不在任何模块 path 下 / 范围重叠 / 设计显式跨模块
```

| 字段 | 回答 | 谁消费 |
|---|---|---|
| `###` 左侧 FQN | 「这是哪个模块」 | test-design 的章节对齐键 |
| 入口 | 「实现从哪进 / 测试文件放哪」 | 测试文件落点（§3.3） |
| 覆盖 | 「这个文件归谁」 | 归属判定、无归属核对 |

- dev-design 保留「新增 / 修改文件」子表；code-analyze 保留「被测文件」，两者同形。
- **没有「测试单元」列**——粒度由 test-design 判。
- 模块分组属**登记层**：它登记磁盘上已有的分组，判定归 `path`，不是设计者的裁量空间。

### 3.3 test-design 的映射

| design.md 分组 | 契约 / 意图 | 测试单元 | 测试面 | 测试文件落点 |
|---|---|---|---|---|
| 模块（entry 已声明） | 有效契约 | 模块 | schema 的 op / 类型 + 描述 | `<entry 目录>/<entry 主干><测试后缀>` |
| 模块（entry 已声明） | 无契约但有公共 API 表 | 模块 | design 公共 API / 源公开导出 | 同上 |
| 模块（entry 已声明） | 无契约也无 API 表 | 文件（降级） | 文件公开导出 | 按文件约定 |
| 模块（`entry = "none"`） | 任意 | 文件 | 文件公开导出 | 按文件约定 |
| 模块（**entry 未声明**） | 有效契约 | 文件（被迫降级） | schema 的 op / 类型 | 按文件约定 |
| 模块 | 纯重构，公开面不变 | 无测试变更 | 既有测试；MUST NOT 新增无意义用例 | — |
| 无归属 | — | 文件 | 文件公开导出 | 按文件约定 |

**命名（entry 已声明时）**：`lib.rs → lib_test.rs`、`index.ts → index.test.ts`、`app.tsx → app.test.tsx`；`main.rs` 例外（无库目标，走内联 `#[cfg(test)]` 或记 `## 不可测试项`）。

**「无测试变更」不能是空白产物**：需写清 design 意图、公开面未变的证据、保留的既有测试。若重构改了公开面，仍必须更新测试——判据是公开面是否变化，不是 commit 措辞。

### 3.4 「无归属」的边界

| 允许 | 禁止 |
|---|---|
| 不在任何模块 `path` 下 | 模块 `path` 内的实现文件（应留在模块章节做补充测试） |
| 跨元素范围重叠（`siblingOverlap` / `ancestorContainment`） | 为图省事而拆出的文件 |

每条必须写原因。范围重叠是 `warn` 级（不是停摆），所以重叠形态的模型**能存在**——这类文件确实可能有两解。

### 3.5 evaluator 判据增量

| 判据 | 增量 |
|---|---|
| dev-design **D10** | 每个变更文件恰在一个模块或无归属；分组与归属读数一致；无归属写原因；**声明了 `entry` 必须写出该字段** |
| code-analyze **CA2** | 同上（「被测文件」语义） |
| test-design **T2** | 「被测文件或模块」列与 `###` 左侧双向一致，**左侧按 FQN 写** |
| test-design **T8-U1** | 有效契约 + entry 已声明 ⇒ FQN；其余 ⇒ 文件路径。**取消「两者同判」** |
| test-design **T12**（新增） | 章节结构：有效契约模块恰一个章节，不得按源文件拆章 |
| test-design **T13**（新增） | 落点：测试文件路径由 `entry` 派生（stem + 测试后缀）；entry 未声明时 MUST NOT 有模块级章节 |
| test-design **T11** | 不变：AC 要求接口协议时契约资产仍须在盘 |

**evaluator 不核对模型自相矛盾**——到它手上时那样的模型已经无法装载（§2.2）。它只需核对「模块分组与归属读数是否一致」。

### 3.6 工具面：不新增

`archi_module` 已出线 `element.path` / `element.entry` / `resolvedEntry`，design 与 test-design 的 executor 可逐个查。新增工具要改五处（挂载清单 / 铸造判据 / 沙箱 / 注入矩阵 / 静态断言），而 evaluator 并不需要冲突工具。

典型 change 的文件数在可接受范围；若实测过多再评估。

---

## 4 裁决与待决

### 4.1 已裁决

| 项 | 裁决 | 依据 |
|---|---|---|
| **G5** test-gen 边界 | **不同批**——test-gen 遵从 test-design 的设计 | `archi-model-path-entry` 已把「测试文件位置」判给 test-design 软提示 |
| **barrel 型 entry** | **接受**——测试以接口协议为准，落点仍在 `index.test.ts` | T13 机械可判，无需「穿透到实现文件」的推导规则 |
| **G10** 静态断言 | 已逐条列出（§5.3） | 行号为 0.7.40 实测值 |
| **G11** spec delta | 留给 proposal 决策 | — |

**G5 的代价必须写进「不含」段**——test-gen 的 5 条现状冲突在本次后仍然存在：

```
「用例」表 5 列 vs 设计侧 4 列 · 测试文件与每个源文件同目录（不看 entry）
G1「源码每个公开方法均被覆盖」· G2「与源码共存同一目录」· G3「`测试文件` 列已创建」

⇒ 模块级测试在 test-gen 侧可能被判 fail 或生成到错误目录。这是已知窗口期，不是缺陷。
```

处置：阶段二落地后跑一次真实 change，验证 test-design 的产物能否被 test-gen 解析。

**barrel 的 13 个实例**（`entry` 落在 2–8 行 re-export）：

```
Desktop.Views.AgentDebug  → views/agent/index.ts      (2 行)   真实现在 agent-debug-view.tsx
Desktop.Components.Ui     → components/ui/index.ts    (45 行)
```

有 schema 的产出正常模块级测试；无 schema 的照 §3.3 降级。

### 4.2 待决：41 个元素没有 entry

**48 个 `path` 非空元素里，只有 6 个声明了 `entry`、1 个写 `"none"`，其余 41 个未声明。**

按旧语言约定做全候选验证，这 41 个的可解性：

| 类别 | 数量 | 说明 |
|---|---|---|
| **可机械推导**（候选集恰一个在盘） | **39** | 一次数据变更即可补，无需人工判断 |
| 多解 | 1（`Desktop.Shell`） | 5 条 path 全是文件，5 个候选都在盘 |
| 无解 | 1（`Desktop`） | `src/` 下无 `index.ts`；推导结果还与 `Backend.Shell` 撞 I8 |

⇒ **41 = 39 + 2**，与归档 proposal 的「`Backend` / `Desktop` 走吞并 Shell，余 39 补 `entry`」吻合。

| 选项 | 后果 |
|---|---|
| A · 接受降级 | 方案对 85% 模块失效，只有 6 个模块受益 |
| B · 前置治理 | 先补 41 个 `entry`（独立变更）再启动，方案完整生效 |
| C · 软提示 + 逐步补 | 未声明即记「建议上游补」，仍降级；渐进生效，不卡死 |

**倾向 C**。**启动前只需回答一个问题**：目标 change 涉及的模块里，未声明 `entry` 的占多少？少 ⇒ C 够；多（如改动 `Desktop.Views.*`）⇒ B 应先行。

**这不阻塞启动**：无论 B 还是 C，本方案的 prompt 条款与 evaluator 判据都是同一套。

### 4.3 倾向未定（可在 proposal 内定）

| # | 项 | 倾向 |
|---|---|---|
| G4 | 工具形态 | 不新增（§3.6） |
| G6 | 「无测试变更」判据强度 | 弱（prompt 条款 + 逐条列证据）——强判据需要「基线」概念或判定器，当前都没有 |
| G9 | 分组起点 | proposal 只列文件，design 分组（少一处漂移源） |
| G7 | 无归属边界 | 已定（§3.4），只需条款化 |
| G17 | 验收方式 | 静态断言 + 一次真实 change 演练；proposal 须明写 |

---

## 5 变更范围

### 5.1 分阶段

| 阶段 | 内容 | 状态 |
|---|---|---|
| **一** | `design.md` 模块层级（FQN / 入口 / 覆盖 + 无归属 + 修改意图）；D10 / CA2 加归属判据 | **本次** |
| **二** | `test-design.md` 粒度：4a 左侧按粒度写、4b 保留 schema 派生；T2 / T8-U1 收紧，T12 / T13 新增 | **本次** |
| ~~三~~ | ~~test-gen 对齐~~ | **不做**——它遵从 test-design 的设计（§4.1） |

一二是 prompt + 判据，同批交付。阶段三不做但不会失控：test-gen 的产物形态由阶段二决定，风险见 §4.1。

### 5.2 实现文件

| 文件 | 改动 |
|---|---|
| `prompts/dev-design-planner.md` | 变更清单加模块层级（FQN / 入口 / 覆盖）+ 无归属 + 修改意图 |
| `prompts/dev-design-evaluator.md` | D10 加归属完整性 + 「声明了 entry 必须写出」 |
| `prompts/code-analyze-planner.md` | 同上（「被测文件」语义） |
| `prompts/code-analyze-evaluator.md` | CA2 加归属判据 |
| `prompts/test-design-planner.md` | 4a 左侧按粒度写；4b 保留 schema 派生；4e 改为模块级验收 |
| `prompts/test-design-evaluator.md` | T2 / T8-U1 收紧；T12 / T13 新增 |
| `write/phase_table_test.rs` | 静态断言反转（§5.3） |

### 5.3 静态断言清单

#### ① `test-design-planner` 侧

| 行 | 现断言 | 改法 |
|---|---|---|
| `4822` | `contains("有契约面 ⇒ 左侧写模块根路径")` | 改 needle 为 `"有契约面 ⇒ 左侧写模块 FQN"` |
| `4823` | `contains("无契约面（该模块没有接口定义）⇒ 降级写源文件路径")` | 保留，末尾补「或 entry 未声明」 |
| `4838-4843` | `matches("### <左侧> -> <测试文件>").count() == 1` | **保留 count == 1**，只改注释为「FQN / 源文件两形态」 |
| `4848-4852` | 自检句在位 | 保留 |
| `4853-4862` | 旧「左侧只许源文件」三条 retired | 保留；**新增** retired：`"左侧写模块根路径"` |

#### ② `test-design-evaluator` 侧

| 行 | 现断言 | 改法 |
|---|---|---|
| `4900` | `contains("左侧为文件路径或模块根路径")` | 改 `"左侧为文件路径或模块 FQN"` |
| `4901` | `contains("有契约面的模块写模块根，两者同判")` | **删除**；替换为 `"有契约面且 entry 已声明 ⇒ 模块 FQN"` |
| `4902` | `contains("被测文件或模块")` | 保留（列名不变） |
| `4903` | `contains("双向没有缺失")` | 保留 |
| `4907` | `contains("T1–T11")` | 改 `"T1–T13"` |
| `4926-4931` | T1–T9 逐行保留 | 保留；**新增** T12 / T13 两行 |
| `5028` | `contains("**左侧为文件路径或模块根路径**")` | 改 `"**左侧为文件路径或模块 FQN**"` |
| `5023-5026` | `!contains("左右两侧为文件路径")` | 保留（旧措辞禁令） |
| `5030-5045` | 零 archi 工具名 | 保留（不新增工具） |

#### ③ 新增断言

| 目标 | 断言 |
|---|---|
| T13 落点规则 | `test-design-evaluator` 含「测试文件与 entry 同级」+ `lib.rs → lib_test.rs` 类示例 |
| entry 未声明的降级 | 含「entry 未声明 ⇒ 文件级」+「MUST NOT 有模块级章节」 |
| planner 取数 | `test-design-planner` 含「从入口读数取」且 `resolvedEntry` / `entry` 零命中（不复述字段名） |
| dev-design 三字段 | 含 FQN / 入口 / 覆盖三件事 +「没有『测试单元』列」的禁令 |

#### ④ 零改动面

`ARCHI_PROMPT_MATRIX`（`3029`，5 维不变）· `compose_test.rs` 的工具集合断言 · `test-gen-*` 的全部断言。

### 5.4 零变化面

- 架构模型零改动（54 元素 / 六文件）；**不补 `entry`**（§4.2）。
- `DiagnosticKind` 11 值 / `ArchiDriftKind` 8 值 / `ArchiApiFindingKind` 11 值 / `ApiError` 3 值——全部不动。
- 工具面：`mount.rs` / `compose.rs` / `compose_test.rs` 零改动。
- DTO / `src/types/generated/**` 零改动 ⇒ 不需要 `bindings:export`。
- `packages/desktop/package.json` patch +1；`src-tauri/Cargo.toml` 不动。
- test-gen 两份 md 零改动；不设计组件接口协议。

### 5.5 启动动作

1. 本篇复制为 `openspec/changes/<name>/explore.md`。
2. `workflow_type` 定稿 `requirement`。
3. proposal 的 AC 覆盖「prompt 条款」「判据（evaluator）」「spec 文本」三面。
4. 「不含」段写明四条：test-gen 不同批（含 5 条冲突窗口期）、不补 41 个 `entry`、不设计组件接口协议、spec delta 范围待定。

---

## 6 风险

| 风险 | 处置 |
|---|---|
| **Prompt-only 可被绕过** | 判据（D10 / T2 / T8-U1 / T12 / T13）才是硬闸；prompt 只给方法与理由 |
| **无归属滥用** | 模块 `path` 内的实现文件禁止进无归属；每条必须写原因 |
| **「无测试变更」滥用** | 需公开面未变的证据；重构改了公开面仍要补测试 |
| **空白 schema / unreadable 被静默降级** | 走 `## 不可测试项`；AC 要求接口协议时 T11 仍 fail |
| **Rust 二进制入口** | 需库目标（`lib.rs` / `mod.rs`）；只有 `main.rs` 时内联测试或记不可测试 |
| **test-only 前提** | 没有实现就没有可执行测试；不为产物完整而生成不可编译测试 |
| **85% 模块无 entry** | 不越界补（§4.2）；把「未声明」当一等状态写进映射表（§3.3） |
| **test-gen 不同批** | 已知窗口期（§4.1）；阶段二后跑真实 change 验证 |
| **barrel 模块产出低价值测试** | 已裁决接受（§4.1）；无 schema 则降级 |

---

## 附录 A · 事实与证据索引

本篇引用的事实（行号为 0.7.40 实测值，改代码后需重核）。

### A.1 本次要改的 prompt 现状

| 事实 | 位置 |
|---|---|
| dev-design 变更清单以文件为入口 | `dev-design-planner.md:20` |
| code-analyze 变更清单是「被测文件」 | `code-analyze-planner.md:19-22`、`:28` |
| test-design 步骤 1 读文件子表 | `test-design-planner.md:16` |
| 4a 允许同一模块根多次 | `test-design-planner.md:18-20` |
| 4e 每个源文件入验收范围 | `test-design-planner.md:25` |
| T2 / T10 / T11 / T8-U1 | `test-design-evaluator.md:43` / `:51` / `:52` / `:60` |
| 「同一模块根可出现多次」写进 spec | `desktop-phase-prompts/spec.md:105`、`:146` |
| 工具引用纪律表 | `desktop-phase-prompts/spec.md:81-91` |

### A.2 test-gen 现状（本次不动，但决定「不含」段）

| 事实 | 位置 |
|---|---|
| generator 零 archi 工具，只读 `test-design.md` + 源码 | `test-gen-generator.md:5` |
| 「用例」表按 5 列解析 | `test-gen-generator.md:13` |
| 测试文件与每个源文件同目录 | `test-gen-generator.md:17-24` |
| G1 / G2 / G3 | `test-gen-evaluator.md:47` / `:48` / `:49` |

### A.3 归属与入口

| 事实 | 位置 |
|---|---|
| `OwnerIndex` 归一 / `owner_of` 两结果 | `scan/owner.rs:53` / `:104-133` |
| `Owner` 恰两变体 | `scan/owner.rs:27-35` |
| 生成物索引（`.i` 由 entry 派生） | `scan/owner.rs:71-92` |
| `EntryState` 三态 / `EntryAbsence` 两态 | `paths.rs:85-97` / `dto.rs:534-541` |
| `entry_state` / `generation_entry` / `resolve` | `paths.rs:416-418` / `:424-426` / `:436-448` |
| `main_root`（`path.first()` 唯一字面点） | `paths.rs:514-517` |
| `form_of`（只由入口自身派生） | `paths.rs:521-535` |
| `within_path` / `range_covers` | `paths.rs:470-512` |
| `duplicate_root` / `duplicate_entry` | `paths.rs:679` 起 |
| `ArchiResolvedEntry` | `dto.rs:560-567` |
| 写面第 6 条（同根 + 同入口） | `edit/warnings.rs:124-180` |
| `workspace_render` 无第二道闸（注释明写） | `api/render.rs:1-16` |

### A.4 词表与档位

| 事实 | 位置 |
|---|---|
| `DiagnosticKind` 11 值 | `dto.rs:113-135` |
| `ElementKind` 3 值（`domain` 退役） | `dto.rs:19-28` |
| `ArchiDriftKind` 8 值 | `drift/report.rs:129-138` |
| `ArchiApiFindingKind` 11 值 | `drift/report.rs:397-422` |
| `FixScope` 9 值 + `layer()` 两层 | `drift/report.rs:256-322` |
| 档位函数 `tier` / `severity` / `drift_severity` | `drift/report.rs:182-242` |
| `gate` 退出定级的 spec 口径 | `desktop-archi-drift/spec.md:109` |
| `apiEntryMissing` 判定 | `api/check.rs:131-142` |
| 相位步序列 | `phase_table.rs` 的 `*_STEPS` 常量 |

### A.5 相关文件

**prompt（本次主战场）**

- `crates/core/workflow/src/prompts/` 下的 `dev-design-planner` / `dev-design-evaluator` / `code-analyze-planner` / `code-analyze-evaluator` / `test-design-planner` / `test-design-evaluator`（`.md`）

**静态断言**

- `crates/core/workflow/src/write/phase_table.rs` / `phase_table_test.rs`

**归属与契约面读数**

- `crates/core/archi/src/scan/owner.rs` · `scan/mod.rs` · `dto.rs` · `api/paths.rs` · `drift/report.rs`

**spec**

- `openspec/specs/desktop-phase-prompts/spec.md`（本次必改）
- `openspec/specs/repo-archi-model/spec.md` · `desktop-archi-model/spec.md`（视 proposal 定）

---

## 附录 B · 已否决与作废

保留以免重启同样的讨论。

### B.1 方案 A · 固定「模块定义」表（已弃）

不让 design 写模块层级，而是让 dev-design / code-analyze 写一张状态表（模块 FQN / 模块根 / 源文件 / 契约面 / 入口锚点 / 接口定义 / i 文件），test-design 按状态映射。

**弃用理由**：状态词表更严密、可机械核对，但 `design.md` 要额外一张表、上游要判断的状态多，与「不强制 rigid 结构」冲突。现方案保留了它的 entry 降级规则，只把模块定义融入文件清单层级。

### B.2 给 design 加「前置检查步」（已否决）

两个契约写权相位**本相位就有 `ArchiCheck`**，且与 `ApiGenerate` 相邻——再加一步只是把同一份判据跑两遍（§2.3）。

### B.3 结构诊断新增 `overlappingPath`（已否决）

**否决理由**：① 写面拦不住跨文件冲突——`apply_element_spec` 是纯单文件，自证链不含 `graph.rs` 的自实现诊断；② 爆炸半径过大——结构诊断非空则 `archi_module` / `archi_api` / `archi_drift` / `archi_generate` / 文件树全挂；③ 词表代价。

（后续 `archi-model-path-entry` 确实加了两个结构诊断，但不是为「归属歧义」兜底，而是把「入口越界」「同根 / 同入口」提升为装载期停摆。）

### B.4 作废的说法

| 旧说法 | 现状 |
|---|---|
| 「`Owner` 有三结果，`Ambiguous` 是真分支」 | 恰两变体；`.i.*` 走 entry 索引（§2.1） |
| 「`.i.<ext>` 归属走三候选并集」 | 已退役，改由 `entry` 派生恒等命中（§2.1） |
| 「模块根写哪一条 path」 | `entry` 与 `path` 已解耦；模块根 = `entry`（§3.2） |
| 「`entry` 缺省由语言约定推导」 | 已删；三态显式 |
| 「`api = none` 即无入口」 | 已删；「无入口」只能写 `entry = "none"` |
| 「`workspace_render` 有根唯一前置闸」 | 已删除——装载期停摆让闸不可达 |
| 「`ambiguousOwner` 升 P1 恒 `error`」 | 该 kind 已退役；同根/同入口改为装载期停摆（§2.2） |
| 「`gate` 参与定级 / 是 ratchet」 | 已退出定级（§2.2） |
| 「`generatedPath` 在 requirement 流恒为 null ⇒ 硬缺口」 | 过虑。test-design 不需要它（§3.1） |
| 「测试面 = i 文件类型 / 签名 + schema 描述」 | 改为「测试面 = schema 的 op / 类型」（§3.1） |
| 「entry 缺失 ⇒ 不能做模块级测试」 | 更准确：entry 是唯一落点锚，未声明只能降级（§4.2） |
