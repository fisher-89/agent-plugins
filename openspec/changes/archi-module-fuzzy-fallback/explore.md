# archi_module 的模糊兜底：让「元素不存在」变成自纠通道

workflow_type: requirement

## 需求与靶子

用户原话：「给 Agent 的架构查询工具增加关键字搜索功能」。澄清后靶子定为 **B：给 `archi_module` 加模糊兜底——FQN 敲错或只记得关键字时给相似候选**。

关键前提：`archi_search`（关键字「发现」）**已经存在**且规格完备（分词 AND、大小写不敏感、语料 = FQN / summary / metadata 值 / 资产路径）。所以本需求不是新增搜索工具，而是补 `archi_module` 的**失败面**。

## 关键发现

### 1. 规格早已承诺，实现只兑现了一半

`openspec/specs/desktop-archi-agent/spec.md:53`：

> 元素不存在 SHALL 返回可诊断 `Err`（**附近似 FQN** 或总量提示），MUST NOT 返回空对象。

现状（`core/archi/src/dto.rs:1059`）只有后一半：

```
元素不存在：Backend.Infra.ArchiRuntim（模型共 54 个元素；省略 element 参数可看全部元素薄概览）
```

「近似 FQN」零实现——git 追溯该句随 `archi-graph-doc-agent` 归档合入，属规格欠账，不是被删的旧实现。

### 2. 同一句错误文案有四处独立拼装

| 位置 | 工具面 | 现状文案 |
|---|---|---|
| `core/archi/src/dto.rs:1059` | `archi_module` | `元素不存在：{fqn}（模型共 N 个元素；省略 element…)` |
| `core/archi/src/relation.rs:33` | `archi_relation` | `元素不存在：{from}（模型共 N 个元素）` |
| `core/archi/src/api/mod.rs:542` | `archi_api` bootstrap | `元素不存在：{element}（模型共 N 个元素）` |
| `core/archi/src/edit/messages.rs:86` | `archi_element` / `archi_relation` 写面 | 判据句「元素不存在」+ 事实段（清单或总数） |

若四处各写一份模糊匹配，就是仓库最忌讳的「第二份实现」。正确形态是**候选算法单点**（新模块 `suggest.rs`），四处只拼句。

### 3. 规模允许「每次现算，零索引」

本仓架构模型：**54 个元素，最长 FQN 41 字符**。全量 Damerau 距离计算约 9 万次字符比较，可忽略 ⇒ 符合 `archi_search` 的「零缓存、每次现算」纪律，不引入第二事实源。

## 算法实验：三种度量，两种翻车

用真实 54 个 FQN 跑了三组实验（临时脚本，已删）。

### 度量 A：`min(全串距离, 末段距离)`

| 输入 | Top1 | 判定 |
|---|---|---|
| `Backend.Infra.ArchiRuntim` | `Backend.Infra.ArchiRuntime` ✅ | 对 |
| `Backend.Inf` | `Desktop.Views.Info` ❌ | 末段 `inf`≈`info` 压过正确的前缀延伸 |
| `Desktop.Components.Agent.Message` | `Desktop.Views.Welcome` ❌ | 纯噪声 |
| `Nonexistent` | 3 条距离 8 的垃圾 ❌ | 无阈值门 |

### 度量 B：两级编辑距离（段级插入/删除代价 1 + 段内字符距离）

| 输入 | Top1 | 判定 |
|---|---|---|
| `Backend.Infra.ArchiRuntim` | `Backend.Infra`（父容器）❌ | 前缀容器天然距离最小，霸榜 |
| `Desktop.Components.Standard.Dialog` | `Desktop.Components.Standard` ❌ | 同上，正确候选 `Dailog` 被挤掉 |
| `ArchiRuntime` 等单段输入 | `Backend` / `Desktop` ❌ | 单段对单段时「删段+插段」恒等于 2，永远压过真实相似 |

根因：把「结构差异」与「字符差异」塞进一个度量，父容器和小段数永远占便宜。

### 度量 C（采用）：可命名判据分档，不做统一打分

```
段序列 = 小写 + 非字母数字归一为分隔后的点分段（不拆驼峰：ArchiRuntime 是一段）

档 0  段序列完全相等                         ← 只差大小写 / 分隔符写法
档 1  输入段序列是候选段序列的子序列          ← 漏层：Backend.Archi ⊂ Backend.Core.Archi
档 2  段数相等 + 前缀段全等 + 末段是候选末段的前缀  ← 没打完：Backend.Inf → Backend.Infra
档 3  段数相等 + 前缀段全等 + 末段 Damerau 距离 ≤ 1 ← 拼写：ArchiRuntim / Dialog→Dailog
档 4  输入单段 + 与候选末段相等或 Damerau 距离 ≤ 1  ← 只记得尾巴：ArchiRuntime / Store

排序：档号升序 → 档 1 内多余段数升序 → FQN 字典序；取前 3 条；零候选则不追加任何句
```

验证结果（真实语料）：

| 输入 | 命中 | 档 |
|---|---|---|
| `Backend.Infra.ArchiRuntim` | `Backend.Infra.ArchiRuntime` | 2 |
| `Backend.Archi` | `Backend.Core.Archi` | 1 |
| `ArchiRuntime` | `Backend.Infra.ArchiRuntime` | 4 |
| `Desktop.Components.Standard.Dialog` | `Desktop.Components.Standard.Dailog` | 3 |
| `backend.core.archi` | `Backend.Core.Archi` | 0 |
| `Backend/Infra/ArchiRuntime` | `Backend.Infra.ArchiRuntime` | 0 |
| `Backend.Inf` | `Backend.Infra` | 2 |
| `Backend.Infa` | `Backend.Infra` | 3 |
| `Core` / `Store` / `Agent` / `Archi` | 各自正确 | 1 / 4 / 4 / 4 |
| `Nonexistent` / `xyzzy` / `Foo` / `Runtime` | **零候选** ✅ | — |

已知接不住（复合错法，交给 `archi_search` 兜底）：

- `Backend.Infra.Archi.Runtme`（多一层 + 错字）
- `Desktop.Components.Agent.Message`（漏中间层 + 单复数）
- `Backend.Inf.AgentRuntime`（漏层 + 末段精确）
- `ArchiRun`（截断到 3 字符）

仓库里还有个天然回归样本：真实元素名拼错成 `Desktop.Components.Standard.Dailog`（应为 `Dialog`）——档 3 正好用它做正向用例。

## 设计的硬边界

| 边界 | 说明 |
|---|---|
| **零 DTO 变更** | 候选只进 `Err: String`，不进响应体 ⇒ 零 `specta::Type`、零 TS bindings、零 `bindings:export` |
| **零隐式解析** | 档 0 命中（只差写法）**仍 `Err`**，候选只是提示；agent 自己决定是否用。与 fail-closed 一致 |
| **零打分** | 「档号 + 字典序」是确定性判据序，不是相关度排序；不引入权重、不引入索引 |
| **单一判据** | 候选算法单点在新模块（`core/archi/src/suggest.rs`），四处「元素不存在」只拼句 |
| **零读盘** | 入参是 `&Model` + 查询串，纯计算 |
| **不越权** | 候选只做「近似到某个具体元素」；「模糊列举」（如 `Runtime` 想找所有 *Runtime）归 `archi_search` |

## 数据流

```
agent 调 archi_module(element="Backend.Infra.ArchiRuntim")
        │
        ▼
dto::module_detail ──命中?── 否 ──┐
        │                          ▼
        │                 suggest::near(model, query)
        │                          │  段归一 → 五档判据 → 排序 → top3
        │                          ▼
        │              ["Backend.Infra.ArchiRuntime"]
        ▼
   Err 文案（多行）：
     元素不存在：Backend.Infra.ArchiRuntim（模型共 54 个元素）
     近似候选：
       Backend.Infra.ArchiRuntime —— 架构漂移门禁执行体 + 生成物写盘单点：取输入…
     省略 element 参数可看全部元素薄概览
        │
        ▼
   tools::cap_result → is_error 回灌 → agent 复制候选重调
```

## 涉及面清单（实现时）

| 文件 | 动作 |
|---|---|
| `core/archi/src/suggest.rs` | **新增**：归一化 + 五档判据 + 排序 + 上限 |
| `core/archi/src/suggest_test.rs` | **新增**：真实回归样本（含 `Dailog`）+ 零候选边界 + 排序稳定性 |
| `core/archi/src/lib.rs` | 挂 `pub mod suggest;` 与出口 |
| `core/archi/src/dto.rs` | `module_detail` 未命中分支改为「候选句 + 原提示」 |
| `core/archi/src/dto_test.rs` | 未知 FQN 两形态：有候选 / 零候选（逐字断言） |
| `openspec/specs/desktop-archi-agent/spec.md` | archi_module 契约补候选判据 + scenario；把「附近似 FQN」从一句承诺展开成判据表 |
| `packages/desktop/package.json` | patch bump（0.7.42 → 0.7.43） |

## 已裁决（对话结论）

| 分叉 | 裁决 | 说明 |
|---|---|---|
| 范围 | **只改 `archi_module` 一处** | 对应 `spec:53` 原话；其余三处 `suggest` 单点留好，后续可跟进 |
| 候选形态 | **FQN + 一行 summary** | 偏离 `db_tool` 的纯清单先例，换取「一次选对、省一次往返」 |
| 档 0（只差写法） | **不特殊化、不直接成功** | 与其他档位同形态：`Err` + 候选；零隐式改写输入，零额外标注 |

### 文案样例（多行，沿用 `diagnostics_error` 的多行先例）

```
元素不存在：Backend.Infra.ArchiRuntim（模型共 54 个元素）
近似候选：
  Backend.Infra.ArchiRuntime —— 架构漂移门禁执行体 + 生成物写盘单点：取输入…
  Backend.Infra.AgentRuntime —— rig 驱动的 agent 会话运行时与工具沙箱
省略 element 参数可看全部元素薄概览
```

零候选时退回原文案（零噪声）：

```
元素不存在：Foo.Bar（模型共 54 个元素；省略 element 参数可看全部元素薄概览）
```

### summary 的长度预算

写面 `WRITE_LIMITS.text = 512`，真实模型最长摘要 55 个汉字。候选摘要建议**单点截断到 60 字符**（含 `…`）：
- 3 条候选 ≈ 200 字符，Err 文案可读性可控；
- 与 `tools::cap_result`（30 KB 单结果上限）不同量级，不需要走 `bounded`；
- 截断常量单点定义，测试锚「超长摘要被截断且留 `…`」。

### 剩余小决策（实现时定，不阻塞）

- 候选上限固定 3 条（文案长度与召回率的折中；54 元素规模下够用）。
- `archi_search` 零命中**不**复用候选（范围外；它是「发现」面，零命中是合法结果）。
- 候选句用 `；` 分隔还是换行缩进——建议换行缩进，与 `diagnostics_error` 同款。

## 附录：为什么不是「给 archi_module 加 query 参数」

用户选项里的另一条路是让 `archi_module` 接受关键字。否决理由：

- 与 `archi_search` 的职能分工（定位 vs 发现）冲突，矩阵与 preamble 都要重写；
- 会引出「两个工具做同一件事」的第二份语义；
- 候选兜底不需要新参数、不改工具定义、不改注入矩阵，是**最小可辨识差异**。
