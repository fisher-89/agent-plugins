# 提案: archi-module-fuzzy-fallback

> **变更**: archi-module-fuzzy-fallback（explore 标题「archi_module 的模糊兜底：让「元素不存在」变成自纠通道」）
> **日期**: 2026-12-07
> **状态**: draft（requirement 轮；explore 的三处裁决已落地，剩余的小决策在本轮一并锁定）
> **来源**: 本 change 目录 `explore.md` 全篇——§需求与靶子（靶子 B）/ §关键发现 1–3（规格欠账、四处拼装、规模实测）/ §算法实验 A–C（三度量两翻车）/ §设计的硬边界 / §数据流 / §涉及面清单 / §已裁决（三处分叉）/ §附录（为什么不是加 `query` 参数）。事实锚点已按本仓当前代码复核（版本号一处校正见 §提案五）。
> **性质**: **失败面判据轮**——把 `archi_module` 的「元素不存在」从一句承诺变成可执行判据（段序列五档 + 三键确定性序 + 上限 3 + 摘要预算）。候选只进 `Err: String`：零 DTO / 零 `specta::Type` / 零 IPC / 零绑定 / 零工具参数面 / 零描述面 / 零注入矩阵 / 零判据新 kind。
> **不含（范围收口，出现 diff 即误改）**：
> ① **只改 `archi_module` 一处**——`archi_relation`、`archi_api` 的 `bootstrap`、写面反馈三处「元素不存在」文案逐字不变（`suggest` 单点为后续轮预留，本轮 MUST NOT 顺手接线）；
> ② **不动 `archi_search`**——零命中是发现面的合法结果，MUST NOT 复用候选；MUST NOT 扩其语料 / `scope`；
> ③ **不给 `archi_module` 加 `query` / `keyword` 参数**（explore 附录的否决理由：与「定位 vs 发现」分工冲突，会引出两个工具做同一件事的第二份语义）；
> ④ **不做相关度打分、不做索引、不做跨调用缓存**——「档号 → 档 1 内多余段数 → FQN 字典序」是确定性判据序，不是相似度排序；
> ⑤ **档 0 不特殊化**——只差写法（大小写 / 分隔符）仍 `Err`，MUST NOT 隐式改写 `element`、MUST NOT 在文案里标注「已纠正」；
> ⑥ **不动知识骨架与相位 prompt**——候选在工具响应里自解释，`archi-knowledge.md` 体量锚与 14 份角色 prompt 逐字不变；
> ⑦ **不动前端 / 画布 / 契约面板 / 生成物**——候选不进任何 DTO 与 IPC。

---

## 问题

### 一 · 规格早承诺「附近似 FQN」，实现只兑现了后一半

`desktop-archi-agent` 的 `archi_module` 契约早已写死（`openspec/specs/desktop-archi-agent/spec.md:53`）：

> 元素不存在 SHALL 返回可诊断 `Err`（**附近似 FQN** 或总量提示），MUST NOT 返回空对象。

现状只有后半句（`crates/core/archi/src/dto.rs:1069`–`1073`）：

```
元素不存在：Backend.Infra.ArchiRuntim（模型共 54 个元素；省略 element 参数可看全部元素薄概览）
```

git 追溯该句随 `archi-graph-doc-agent` 归档合入 ⇒ **规格欠账**，不是被删掉的旧实现。代价落在 agent 面上：FQN 差一个字符时，唯一出路是「省略 `element` 换 54 条薄概览再自己比对」。`archi_search` 救不了这一类——它的判据是「候选文本**包含**关键词」，`ArchiRuntim`（少一个 `e`）零命中；而且拿「发现」去补「定位」的输入错误，本来就错位。

### 二 · 同一句文案四处独立拼装 —— 判据必须落在单点

| 位置 | 工具面 | 现状文案 |
|---|---|---|
| `crates/core/archi/src/dto.rs:1069` | `archi_module` | `元素不存在：{fqn}（模型共 N 个元素；省略 element 参数可看全部元素薄概览）` |
| `crates/core/archi/src/relation.rs:31` | `archi_relation` | `元素不存在：{from}（模型共 N 个元素）` |
| `crates/core/archi/src/api/mod.rs:540` | `archi_api` 的 `bootstrap` | `元素不存在：{element}（模型共 N 个元素）` |
| `crates/core/archi/src/edit/messages.rs:86` | 写面反馈（`archi_element` / `archi_relation`） | 判据句「元素不存在」+ 事实段（清单或总数） |

四处若各写一份模糊匹配，就是仓库最忌讳的「第二份实现」。正确形态是**候选判据单点**（新面 `archi::suggest`），四处只拼自己的首句与指路句。本轮只接线 `archi_module`，另三处逐字不变。

### 三 · 「挑一个字符串距离」这条路实测翻车两次

本仓模型规模（实测）：**54 个元素，最长 FQN 41 字符**。全量 Damerau 计算约 9 万次字符比较，可忽略 ⇒ 允许「每次现算、零索引」，与 `archi_search` 的既有纪律同款。用真实 54 个 FQN 跑过两种常识度量，都翻车：

| 度量 | 翻车形态 | 根因 |
|---|---|---|
| A `min(全串距离, 末段距离)` | `Backend.Inf` → `Desktop.Views.Info`；`Desktop.Components.Agent.Message` → `Desktop.Views.Welcome`；`Nonexistent` 也吐 3 条垃圾 | 末段相似（`inf`≈`info`）压过正确的前缀延伸；无阈值门 |
| B 两级编辑距离（段级增删 + 段内字符距离） | `Backend.Infra.ArchiRuntim` → `Backend.Infra`（父容器）；`ArchiRuntime` 等单段输入 → `Backend` / `Desktop` | 「结构差异」与「字符差异」塞进一个度量，父容器与小段数永远占便宜 |

结论：问题不在「选哪个距离」，而在**一个连续量承载不了两类差异**。采用 explore 的度量 C——**可命名判据分档**（下节），不做统一打分。

### 四 · 一句话

**这不是「给工具加个搜索」，而是「把失败面变成自纠通道」**：判据必须可命名（能逐档写出正例与反例）、可复现（同输入同输出）、有上限（文案可读），且**不隐式解析**——候选是给 agent 的重调线索，不是替它做决定。

---

## 提案

### 一 · 判据：段序列归一 + 五档（逐档独立判定）

```
段序列 = ASCII 小写 + 非字母数字归一为分隔后的点分段（丢弃空段；不拆驼峰：ArchiRuntime 是一段）

档 0  段序列完全相等                                ← 只差大小写 / 分隔符写法
档 1  输入段序列是候选段序列的子序列                 ← 漏层：Backend.Archi ⊂ Backend.Core.Archi
档 2  段数相等 + 前缀段全等 + 末段是候选末段的真前缀   ← 没打完：Backend.Inf → Backend.Infra
档 3  段数相等 + 前缀段全等 + 末段 Damerau 距离 ≤ 1   ← 拼写：ArchiRuntim / Dialog → Dailog
档 4  输入单段 + 与候选末段相等或 Damerau 距离 ≤ 1    ← 单段末段拼写：ArchiRuntim → Backend.Infra.ArchiRuntime
```

三条把度量 A / B 的翻车点显式挡住：

- **「前缀段」= 除末段外的所有段** ⇒ `Backend.Inf.AgentRuntime`（前缀段 `backend` / `inf`）MUST NOT 命中 `Backend.Infra.AgentRuntime`（前缀段 `backend` / `infra`）——复合错法不被硬凑；
- **档 2 / 3 要求段数相等** ⇒ 父容器（段少）与新输入（段多）进不了同一档，`Backend.Infra` 不再霸榜 `Backend.Infra.ArchiRuntim`；
- **档 4 只在单段输入** ⇒ 多段输入不会退化成「跟任何末段比」。

真实语料回归样本（explore 实测，提案原样收下为验收锚）：

| 输入 | 首条候选 | 档 |
|---|---|---|
| `Backend.Infra.ArchiRuntim` | `Backend.Infra.ArchiRuntime` | 3 |
| `ArchiRuntim`（单段、末段拼写） | `Backend.Infra.ArchiRuntime` | 4 |
| `Backend.Archi` | `Backend.Core.Archi` | 1 |
| `ArchiRuntime` / `Store` / `Agent` / `Core` | 各自正确 | 1（单段**全等**由子序列档覆盖，多余段数决定深浅；档 4 只接单段**拼写**） |
| `Desktop.Components.Standard.Dialog` | `Desktop.Components.Standard.Dailog`（仓库里的真实错拼元素名） | 3 |
| `backend.core.archi` / `Backend/Infra/ArchiRuntime` | 各自正确元素 | 0 |
| `Backend.Inf` / `Backend.Infa` | `Backend.Infra` | 2 / 3 |
| `Nonexistent` / `xyzzy` / `Foo` / `Runtime` | 零候选 | — |

已知接不住（复合错法，交给 `archi_search` 与薄概览兜底）：`Backend.Infra.Archi.Runtme`（多一层 + 错字）、`Desktop.Components.Agent.Message`（漏中间层 + 单复数）、`Backend.Inf.AgentRuntime`（漏层 + 末段精确）、`ArchiRun`（截断到 3 字符）。**这是有意的召回边界**，不是待修的缺陷：把这几类也接住需要放开「段数相等」，代价是父容器重新霸榜。

### 二 · 排序、上限与摘要预算

- 排序：**档号升序 → 档 1 内「多余段数」升序 → FQN 字典序**（三键确定性序）；取前 **3** 条。
- 摘要逐条截断到 **60 字符以内（含 `…`，按字符计）**：3 条候选 ≈ 200 字符，`Err` 可读性可控；与 `tools::cap_result`（单结果上限）不同量级，故不走 `bounded`，只走本模块的常量。
- 两个数字（条数 / 摘要预算）**常量单点**，调用方 MUST NOT 写字面量（测试以常量锚定，改预算不改测试逻辑）。
- 同一输入连续两次调用逐字相等（零缓存、零索引、零 `HashMap` 迭代序渗入）。

### 三 · 文案两形态（逐字）

有候选（多行，换行 + 两空格缩进，与 `diagnostics_error` 的多行先例同款；示例取 `element = "Agent"`，三条候选同属档 1，多余段数依次 2 / 2 / 3）：

```
元素不存在：Agent（模型共 54 个元素）
近似候选：
  Backend.Core.Agent —— agent 会话的领域契约与词表
  Desktop.Components.Agent —— agent 会话组件的统一出口
  Desktop.Components.Agent.AgentBlocks —— 消息块与工具块的呈现
省略 element 参数可看全部元素薄概览
```

单条候选同款（`Backend.Infra.ArchiRuntim` → 只一行 `  Backend.Infra.ArchiRuntime —— …`：该输入在档 3 只有这一个候选——父容器 `Backend.Infra` 段数不等，`Backend.Infra.AgentRuntime` 末段距离远大于 1）。

零候选（单行，**逐字等于现状文案**，零噪声）：

```
元素不存在：Foo.Bar（模型共 54 个元素；省略 element 参数可看全部元素薄概览）
```

候选行形 `  <FQN> —— <一行 summary>`；`summary` 缺席时只出 `  <FQN>`（零 `——`、零占位符）。两形态的 `is_error` 恒为真、响应体恒为空。

### 四 · 单点边界：算法与行渲染都在 `archi::suggest`

| 面 | 归属 | 边界 |
|---|---|---|
| 归一化 / 五档判据 / 排序 / 上限 / 行渲染 | `archi::suggest`（新面） | 入参 `&Model` + 查询串；纯计算、零读盘、零索引；两个上限常量在此 |
| 首行（`元素不存在：…`）+ 末句（薄概览指路）+ 零候选回退 | `archi::dto` 的 `module_detail` 未命中分支 | 只拼句，MUST NOT 在此算距离或拼候选行（第二份判据即违约） |
| 其余三处「元素不存在」 | 各自现状 | 本轮零改动；后续接线只需替换首行拼装，判据与行渲染复用 `suggest` |

### 五 · 与 explore 的收口（含一处实测校正）

| 项 | explore 状态 | 本提案 |
|---|---|---|
| 范围 | 已裁：只改 `archi_module` | 定稿：四处里只接一处，另三处逐字不变（MUST NOT 顺手接线） |
| 候选形态 | 已裁：FQN + 一行 summary | 定稿：`  <FQN> —— <summary>`；**`summary` 缺席只出 FQN**（explore 未覆盖的边界，本轮补定） |
| 档 0 | 已裁：不特殊化、不直接成功 | 定稿：`Err` + 候选项，零隐式改写、零「已纠正」标注 |
| 候选上限 | 待定（建议 3） | 定稿：3，常量单点 |
| 分隔符 | 待定（建议换行缩进） | 定稿：换行 + 两空格缩进 |
| 摘要预算 | 待定（建议 60 字符含 `…`） | 定稿：60 字符、按字符计、常量单点 |
| `archi_search` 零命中复用候选 | 已裁：不做 | 定稿：不做（范围外；发现面零命中是合法结果） |
| 版本号 | explore 记 `0.7.42 → 0.7.43` | **校正**：当前 `packages/desktop/package.json` 是 `0.7.47` ⇒ 本轮 `0.7.47 → 0.7.48`（explore 的数是当时的实测） |
| **理由文档** | explore 未涉及 | 本相位给 `Backend.Core.Archi` 的模块文档补初稿：面地图加候选面一行、不变量加「候选是提示，不是解析」一条；**拓扑与登记零改动，接口定义零改动**（候选面无可进契约的纯标量操作） |

---

## 能力

### 新增能力

**无。** 载体全部是既有能力：`archi_module` 的工具契约归 `desktop-archi-agent`（规格欠账那句就在该能力的 `archi_module` requirement 里）。

### 修改的能力（一项）

| 能力 | delta | 改什么 |
|---|---|---|
| `desktop-archi-agent` | MODIFIED ×1 | 「archi_module 只读工具的定位契约」：`元素不存在` 那条从「（附近似 FQN 或总量提示）」展开成「五档判据表 + 十一条子纪律」（归一化 / Damerau 口径 / 前缀段 / 排序与上限 / 零候选回退 / 两形态文案 / 候选行与摘要预算 / 零隐式解析 / 单一判据 / 不进响应体 / 范围边界）；既有 14 个 scenario 逐字保留，追加 5 个（未知 FQN 给候选 / 零候选退回单行 / 只差写法仍 `Err` / 上限与摘要预算 / 其余三处零随动） |

### 零 delta 的能力（出现 spec diff 即误改）

| 能力 | 理由 |
|---|---|
| `desktop-archi-model` | 模型格式、解析、结构诊断、写回原语族、IPC 契约零改动；候选读的是已装载的内存模型（`&Model`），不新增字段、不新增诊断 |
| `desktop-archi-drift` / `desktop-archi-gate` | 漂移判定与门禁零改动：不新增 `ArchiDriftKind`、不改 `FixScope`、不动扫描面与报告形状 |
| `desktop-archi-api` / `desktop-archi-api-check` | 接口定义与 `archi_api` 三动作零改动；候选面无可进契约的纯标量操作（`$defs` 与 ops 零新增） |
| `desktop-ipc-type-bindings` / `desktop-app-shell` | 零 DTO 变更 ⇒ 零 `specta::Type`、零命令、零 `bindings:export` |
| `desktop-phase-prompts` | 14 份角色 prompt 零改动（工具名集合与用法不变；候选是工具响应内的自解释文案） |
| `desktop-archi-chat` / `desktop-archi-canvas` / `desktop-archi-contract-panel` | 前端零触点（零 IPC、零 DTO） |
| `repo-archi-model` | 本仓模型内容零改动（54 元素 / 142 关系，`gate` 全 `off`） |

---

## 变更范围

### 涉及模块

| 模块 FQN | kind | 预期 path | 本 change 的触点 |
|---|---|---|---|
| `Backend.Core.Archi` | package | `./packages/desktop/src-tauri/crates/core/archi/` | ① 新增候选面（归一化 / 五档判据 / 排序 / 上限 / 行渲染的单一判据）；② 模块详情投影的未命中分支换面（两形态文案）；③ crate 根模块声明加一行（与检索面同址同形）；④ 该元素的模块文档补初稿；⑤ 模块级测试与断言面（含 `Desktop.Components.Standard.Dailog` 这一真实错拼回归样本） |

> **登记预测**：`Backend.Core.Archi` 的 `path` / `entry` 零改动（新面落在既有 `path` 覆盖范围内）；零新增元素、零新增关系 ⇒ `relation.apis` 预测为空集。拓扑（54 元素 / 142 关系）**零改动**。
> **版本纪律**：`packages/desktop/package.json` patch +1（`0.7.47 → 0.7.48`）。该文件不属任何元素的 `path` 覆盖（`Backend` 只到 `src-tauri/`、`Desktop` 只到 `src/`），故不进上表；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随，`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动。

### 禁止修改模块

| 模块 FQN | 预期 path | 为什么必须零 diff |
|---|---|---|
| `Backend.Infra.AgentRuntime` | `./packages/desktop/src-tauri/crates/infra/agent/` | `archi_module` 的执行体只把 `archi::dto` 的 `Err` 透传给 agent（零拼装、零判据）；archi 工具的描述面、参数 schema、`ToolTier` / `ToolExec` 归属与注入矩阵逐字不变 |
| `Backend.Infra.ArchiRuntime` | `./packages/desktop/src-tauri/crates/infra/archi/` | 漂移判定与门禁执行体零改动（无新判据 kind、`FIX_HINT` 与报告形状不变） |
| `Backend.Shell` | `./packages/desktop/src-tauri/src/` | 九个 IPC 命令的清单与签名零改动（候选不进 DTO，无新命令） |
| `Desktop` / `Desktop.GeneratedBindings` | `./packages/desktop/src/` | 前端与生成绑定零改动：零 `specta::Type` ⇒ `bindings.ts` / `bindings.zod.ts` 零 diff，MUST NOT 跑 `bindings:export` |

### 架构写面（拓扑 / 登记 / 文档）

| 面 | 本相位处置 |
|---|---|
| 拓扑（元素 / `kind` / 层级 / 关系） | **零改动**——`suggest` 是 `Backend.Core.Archi` 内部的一个面，不是新元素；也不产生新的跨元素依赖 |
| 登记（`path` / `entry` / `relation.apis`） | **零改动**——既无新元素，也无新关系 |
| 模块文档（理由） | 给 `Backend.Core.Archi` 落初稿两处：面地图加「候选兜底」一行、不变量加「候选是提示，不是解析」一条。MUST NOT 列导出名 |
| 接口定义（`.schema.json`） | **本相位不写**（接口真值来自代码，归下游契约相位）；预期零变化——候选面返回的是候选项表，不是纯标量操作 |
| 生成物（`.i.*`） | **MUST NOT 调 `archi_generate`**；预期零变化 |

---

## 验收标准

1. **AC-1 · 判据齐备且单点**：候选判据与候选行渲染落在同一处（`archi::suggest`），`dto` 的未命中分支内零距离计算、零候选行拼接；五档各有一正例（档 0 `backend.core.archi`、档 1 `Backend.Archi`、档 2 `Backend.Inf`、档 3 `Backend.Infra.ArchiRuntim`、档 4 `ArchiRuntim`）；归一化不拆驼峰（`archi` 与 `runtime` 不被拆成两段参与匹配）。
2. **AC-2 · 反例不命中**：`Nonexistent` / `xyzzy` / `Foo` / `Runtime` 四例零候选；父容器不霸榜（`Backend.Infra.ArchiRuntim` 的候选内零 `Backend.Infra`）；复合错法（`Backend.Infra.Archi.Runtme` / `Desktop.Components.Agent.Message` / `Backend.Inf.AgentRuntime` / `ArchiRun`）四例零候选。
3. **AC-3 · 确定性排序与上限**：序为「档号 → 档 1 内多余段数 → FQN 字典序」；候选 ≤ 3 条；同一输入连续两次调用逐字相等（零缓存）。
4. **AC-4 · 文案两形态**：有候选 = 四段多行（首行回显入参原文 + 总数、`近似候选：`、候选行、末句）；零候选 = 单行**逐字等于本变更前文案**；两形态 `is_error` 恒真、响应体恒空、`cap_result` 截断单点不变。
5. **AC-5 · 零隐式解析**：三例只差写法（大小写 / 分隔符 / 尾分隔符）均 `Err` 且首条候选为对应元素，文案内零「已纠正 / 已解析为 / 已替换为」，`element` 入参零改写。
6. **AC-6 · 摘要预算**：超长摘要截断到 60 字符以内且以 `…` 结尾（按字符计，CJK 与 ASCII 各一例）；`summary` 缺席的候选行只出 FQN（零 `——`）；条数 / 预算两个数字由常量单点持有（测试遍历常量，不写字面量）。
7. **AC-7 · 零外溢**：其余三处「元素不存在」文案逐字不变；DTO / IPC / `bindings` / 前端 / 模型 TOML / `.schema.json` / `.i.*` 全零 diff；`archi_drift` 仍 54 元素 / 142 关系、`structuralErrors` 空；`archi-knowledge.md` 与 14 份角色 prompt 零 diff。
8. **AC-8 · spec 与版本**：delta 恰一个能力目录（`desktop-archi-agent`），MODIFIED 段为基线整段拷贝后仅「元素不存在」那条实质变化（其余判据句与 14 个 scenario 逐字保留，追加 5 个新 scenario ⇒ 共 19 个）；每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`（标记恰 4 个 `#`）；`## Module Contract` 四表齐备；`package.json` patch +1、`src-tauri/Cargo.toml` 逐字不变。
9. **AC-9 · 架构写面**：拓扑与登记零改动（`archi_drift` 仍 54 元素 / 142 关系、`modelHash` 只随模块文档变动）；`Backend.Core.Archi` 的模块文档两处初稿在位（面地图「候选兜底」行 + 不变量「候选是提示，不是解析」条），且文档内零导出名；`.schema.json` 零写入（`git status` 零命中 `models/**/*.schema.json`）；零 `archi_generate` 调用（`.i.*` 逐字节不变）。

---

## 风险

| # | 风险 | 影响 | 处置 |
|---|---|---|---|
| R1 | **父容器 / 小段数霸榜**（度量 B 的翻车点复发） | 候选首条永远是 `Backend.Infra` 一类容器，等于没有候选 | 档 2 / 3 硬要求「段数相等」+「前缀段全等」；AC-2 以 `Backend.Infra.ArchiRuntim` 的首条候选钉死 |
| R2 | **假阳噪声**（`Runtime` 想找「所有 `*Runtime`」却拿到一堆垃圾） | agent 被误导，多一次往返 | 单段输入的候选只从两条窄门产出：档 1（整段子序列）与档 4（末段拼写 ≤ 1）；其余零候选退回单行；「模糊列举」显式划给 `archi_search`（spec 的范围边界条） |
| R3 | **单段输入指向错误元素**（同名末段多个，如 `Agent`） | 首条候选不是 agent 想要的那个 | 排序是确定性判据序、不是相关度（档 1 内按多余段数再按字典序）；候选只是提示，agent 仍可看第二三条或转 `archi_search`；spec 明写 MUST NOT 引入打分 |
| R4 | **第二份文案 / 第二份判据**（`dto` 顺手自己算距离，或另三处各自复制判据） | 四处文案与判据各写一份，长期漂移 | 判据与行渲染同属 `suggest`；`dto` 只拼首行与末句；其余三处本轮显式不接线，并以 scenario「其余三处零随动」+ AC-7 钉住 |
| R5 | **只差写法仍报错被读成「工具坏了」** | agent 反复试同一输入 | 候选行直接给正确 FQN，可复制重调；spec 明写「候选是提示、不代选」，且 `reading` 与描述面维持「先调本工具」的语义，不引入「自动纠错」承诺 |
| R6 | **摘要截断切在多字节字符中间** | 文案出现乱码 | 按 `chars()` 计字符、不按字节切；AC-6 用 CJK 与 ASCII 两例锚定 |
| R7 | **文案体量**（3 条候选 × 60 字符摘要 + 首末句） | `Err` 变长，占用上下文 | 上限已算过 ≈ 200 字符摘要 + 固定两句，远低于 `cap_result` 单结果上限；条数与预算两个常量单点，后续可调 |
| R8 | **用户期望「搜索工具」而本轮只做失败面** | 需求落差 | explore 已澄清靶子为 B（失败面兜底）；「模糊列举 / 跨字段发现」归既有 `archi_search`，proposal 与 spec 的范围边界条都写明分工 |
| R9 | **后续接线另三处时顺序错**（先接文案、后接判据，或反向） | 三处文案形态与 `archi_module` 不一致 | 接线施工图固定：先复用 `suggest` 的候选项与行渲染，再换各自首行；本轮把 `suggest` 的边界写进 spec，形成基线 |
